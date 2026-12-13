# STR. Text

The chapter `../language/numbers-and-text.md` specifies the string functions and the text of a value.

## STR1 — `string` and `char`

`string` is immutable text: a sequence of Unicode scalar values. It is stored as the native string of each target (`string`, `String`, `String`, `String`).

A Canoa string never holds half of a surrogate pair: no Canoa operation makes one, and `json.decode` rejects one. A string that comes from foreign TypeScript or Kotlin code is not checked in 0.1 (G10, point 10) (decided, C-16). Lab L7 measures the check (ROAD).

`char` is one Unicode scalar value: `char` in Rust, `Unicode.Scalar` in Swift, the code point as an `Int` in Kotlin and as a `number` in TypeScript.

**Why.** Native storage is the only free choice on four targets. A Kotlin `Char` is a UTF-16 unit and cannot hold U+1F600. A `char` as a `number` is 2.4 times faster to loop over on Node than a one-scalar string (107 against 255 µs for 65,536 scalars). Replacing a lone surrogate at the boundary was proposed and is not adopted until its cost is measured.

## STR2 — Scalars, positions and cut functions [0.1] and [next]

A string is a sequence of `char`.

- `for (const c of s)` gives the scalars.
- `s.chars()` gives them as a `char[]`.
- `s.bytes()` gives UTF-8 as `Bytes`.
- `s.isEmpty` is O(1).
- `s.count()` is the number of scalars and costs up to one pass over the text.

There is no `s.length` and no `s[i]`: the errors name `s.count()`, `s.isEmpty`, `for (const c of s)` and `s.chars()`.

**Positions** (decided, C-3): a string keeps whole-number positions. Positions in `s.at(i)`, `s.slice(a, b)`, `s.indexOf(t)` and `s.lastIndexOf(t)` count scalars, and each call costs up to one pass up to the position.

Positions follow the ECMAScript rules of `at` and `slice` (decided, C-15): a negative position counts from the end, and `slice` clamps a position outside the text. `s.at(i)` gives `char?` (`null` outside the text). `s.indexOf(t)` gives `int?`.

For text in the Basic Multilingual Plane the numbers (the count and every position) equal JavaScript's. For text with a scalar above U+FFFF the positions can differ, and the table of STD1 lists this difference (STR3).

**Cut functions** work with no position, at the speed of the native search:

- `s.before(t)`, `s.after(t)`, `s.beforeLast(t)`, `s.afterLast(t)`, `s.stripPrefix(t)`, `s.stripSuffix(t)` (each gives `string?`, `null` when `t` is not there);
- `s.splitOnce(t)` (gives `[string, string]?`);
- `s.split(t)`, `s.lines()`.

`s.lines()` splits the text at each line feed (U+000A) and removes one carriage return (U+000D) right before it: a line ends at `\n` or at `\r\n`. A lone `\r` stays in its line, and no other character ends a line. A line feed at the end of the text starts no empty line, and an empty text has no line (`"".lines()` is `[]`). This is the rule of Rust `str::lines`.

A lint reports `s.at(i)` or `s.slice(i, ..)` in a loop whose counter is `i`, and names `for of` and `s.chars()`.

A runtime answers a position in one step where the platform can tell that the text has one unit for each scalar (the JVM counts with `codePointCount` first; TypeScript tests the piece for a surrogate with one regular expression).

A scanner type for parsers (`s.scanner()`) is **[next]**.

**Why.** No target has a constant-time scalar index. Lab (`canoa/labs/number-tower/README.md`, section 9): a scalar count behind the name `length` costs a field only for Latin-1 text on the JVM and Node; elsewhere it is a pass (3 to 129 µs for 65,536 scalars), and the content of a text changes it by a factor of 10,000 on Node. The index loop `i < s.length; s.at(i)` is 1,300 to 8,400 times slower than `for of` where the count is a pass. Its value also differs from TypeScript's `length` (`"\u{1F600}".length` is 2 there, and `count()` is 1), so by G3 it has another name. On texts of 64 scalars every call takes 155 ns at most. A negative position counts from the end, as for arrays (STD1, rule 2) and as in TypeScript. `at`, `slice`, `indexOf` and `lastIndexOf` keep the TypeScript names and give another result for some text, with no error; so the table of STD1 lists the difference (G3; `canoa-specs/survey/design-lead-rulings.md`, C-3, C-15 and issue 17). `lines()` had a name and no rule. Kotlin `lines()` also ends a line at a lone `\r`, keeps an empty last line and gives `[""]` for an empty text; TypeScript and Swift have no such function. The rule of Rust needs no runtime function on Rust (ruling R1-048).

## STR3 — Functions that take no position

The functions that take no position are `includes`, `startsWith`, `endsWith`, `split`, `trim`, `trimStart`, `trimEnd`, `replaceAll`, `toUpperCase`, `toLowerCase`, `padStart`, `padEnd`, `repeat`, `join`. Each one has one definition in the specification (`../language/numbers-and-text.md`), in terms of scalars, and a table of cases in the conformance suite.

- A search matches scalar by scalar and never normalizes.
- `split` keeps empty parts. `split` with a literal `""` is a compile error that names `s.chars()`: the row `ts-string-split-empty` of SYN14. An empty separator at run time is the trap `invalid argument` (ERR2).
- A text function takes only the arguments of its signature. A position in `indexOf`, `lastIndexOf`, `includes`, `startsWith` or `endsWith`, the limit of `split` and a function as the replacement of `replaceAll` are compile errors. Their rows of SYN14 name the Canoa form: the function on a part of the text (`s.slice(p).includes(t)`), a part of the result (`s.split(t).slice(0, n)`), or `split` and `join` (`s.split(t).join(r)`).
- `s.replaceAll(t, r)` reads `r` from left to right, as TypeScript does: `$$` is one `$`, `$&` is the match, `` $` `` is the text of `s` before the match, and `$'` is the text of `s` after it. Every other `$` is itself. So `"abc".replaceAll("b", "$$&")` gives `"a$&c"`.
- `trim` removes the white space and the line terminators of ECMAScript.
- `toUpperCase` and `toLowerCase` are the full Unicode case mappings with no locale (the final sigma included; G10, point 4).
- `padStart` and `padEnd` count scalars.
- `repeat(n)` with a negative `n` is a trap.

A runtime uses the native function where the conformance table passes and a helper where it does not.

A name is TypeScript's only when the result is TypeScript's or the difference is listed in the table of STD1; a different meaning has a different name.

The table of STD1 lists these text operations in the state "same name, listed difference". Their results differ from TypeScript only for text with a scalar above U+FFFF:

- `at`, `slice`, `indexOf`, `lastIndexOf` (STR2), `padStart`, `padEnd`, and `replaceAll` with an empty `t`, because they count scalars;
- `<`, `<=`, `>`, `>=`, and `sort()` and `toSorted()` on a `string[]`, because they order by scalar (STR5).

**Why.** G3. Lab (`canoa/labs/number-tower/README.md`, section 10; `canoa-specs/survey/critique-numbers-text.md`, STR3): "the native ones" of draft 1 give different answers for five of eleven functions. Swift `split` drops empty parts and matches by canonical equivalence; the three `trim`s remove three different sets; Swift has no `trim`. Helpers needed: Swift for all of them; Rust `trim`; Kotlin `trim` and `padStart`; TypeScript `padStart`. A separator that is empty only at run time cannot be a compile error, so it is a trap. Some functions keep the TypeScript name and give another result for some text, with no error; the table of STD1 prints those inputs, so the difference is not silent (`canoa-specs/survey/design-lead-rulings.md`, issues 17 and 28). TypeScript reads `$` patterns in the replacement of `replaceAll`. A literal replacement gave another result with no error, and a small helper on Rust, Swift and Kotlin avoids it (G3; ruling R1-045).

## STR4 — Templates, builders and append forms

A template compiles to the fastest native text building of the target:

- one `String` with `push_str` in Rust, with whole numbers written through a buffer on the stack;
- chained `StringBuilder.append` calls in Kotlin, never a Kotlin string template;
- a byte writer of the runtime over raw memory in Swift;
- a template literal in TypeScript.

A local `let` string that is only appended to (`+=`) is emitted as a builder on Rust, Swift and Kotlin, and stays a `+=` in TypeScript. The TypeScript runtime reads one character of every string before it encodes the string to bytes, because it cannot tell which strings were built with `+=`. It keeps the result of the read in a variable of the runtime, because an engine drops a read whose result is not used.

**`TextWriter`** in the prelude is the explicit form for text built across functions.

- `TextWriter` is a value with a buffer: a copy copies the buffer; it is changed through `&` (VAL6); TypeScript and Kotlin pass the object itself.
- A template that is the argument of `w.write` is pushed part by part into the writer, with no temporary string.
- `w.toString()` at the last use of `w` moves the buffer in Rust (Swift and the JVM copy).

**Append forms.** Every function that returns `string` is emitted in Rust, Swift and Kotlin in two forms: `name(args)`, and `name_into(out, args)` that appends to the writer of its caller.

- When the body builds its result with a template, or by appending to one local, `name_into` appends the parts.
- When the body does not build text, `name_into` is a wrapper that appends the result.
- A call in append position (a hole of a template, the right side of `+=` on a builder, an argument of `TextWriter.write`) uses the second form. It needs no fact about the body of the callee (MOD7).
- `xs.map(f).join(sep)` in append position is a loop over `xs` that appends.
- A `public` function exports the first form only.
- "Every function" is every `fn` that Canoa emits, methods included. A call of a function value, of an `extern fn` or of an `async fn` in append position uses the first form and appends its result.
- The native name of the append form carries the reserved prefix (ID3), for example `cn_row_into` in Rust, so it never collides with a user name (MOD5).

The builder and the append form exist only for speed. Their plain form is a plain string, and it lands first (ROAD, rule 4).

**Why.** Lab (`canoa/labs/number-tower/README.md`, section 11), one page of 1,000 rows (54 kB): Rust 12.2 µs against 62.0 with `format!` for each row; Swift 23.8 against 270 with interpolation; Kotlin 33.0 with a builder against 2,128 with `+=` (8,945 with class files for JVM 1.8), and a Kotlin template depends on the class-file target. Components that return strings cost 13.7 times (Rust), 5.24 times (Swift) and 1.42 times (Kotlin) without the append form, and 1.48 times at most with it (`canoa-specs/survey/critique-performance.md`, E13). A writer template by the letter of draft 1 cost 270 µs against 152 µs in Rust (`canoa/labs/ownership-model/README.md`, section 5.5). If only a function whose body builds text had the append form, a call would depend on the body of the callee, and the closed list of facts (MOD7) has no such fact. So every function that returns `string` has the append form: no fact is needed, and MOD6 holds. `TextWriter` has its own rule because no other row said whether `const w2 = w` copies the buffer (`canoa-specs/survey/design-lead-rulings.md`, A1, issues 34 and 39). The encoder gets only the string, so a read of the builders alone cannot be implemented. One read of a character before the bytes takes a page built with `+=` from 75.9 µs to 54.7 µs on Bun. On Node the read changes nothing (53.8 µs against 55.5 µs) (`canoa-specs/survey/critique-numbers-text.md`, STR4). The read must keep its result. On Bun 1.4.5 a read whose result is not used gave no gain (about 88 µs, as with no read), and a kept result gave about 67 µs (ruling R1-051).

## STR5 — Equality, order and keys

Two strings are equal when they have the same sequence of Unicode scalar values. No target normalizes: `"\u{E9}"` and `"e\u{301}"` are two strings and two map keys. A string key of a `Map` or a `Set` follows this equality. `includes`, `startsWith`, `endsWith`, `indexOf`, `split` and `replaceAll` match scalar by scalar.

**Order** (decided, C-4): `<` and `compare` order strings scalar by scalar; this is also the order of their UTF-8 bytes, and it agrees with the order of `char`. For strings with a scalar above U+FFFF the result of `<`, `<=`, `>`, `>=` and of `sort()` and `toSorted()` on a `string[]` can differ from the result in TypeScript, and the table of STD1 lists this difference (STR3).

**Mapping.**

- Rust: native.
- TypeScript and Kotlin: `==` is native; `<`, `sort()`, `toSorted()` and the derived order call a runtime comparison that corrects the UTF-16 order for surrogate pairs.
- Swift: generated code never uses `==`, `<`, `hasPrefix`, `contains`, a string literal as a pattern of `switch`, a `Dictionary` or `Set` with `String` keys, or a synthesized `Equatable` or `Hashable` for a type that holds a string. It calls runtime functions on the UTF-8 bytes (the native `==` first, then `memcmp` on the contiguous storage), and the runtime map hashes the bytes. `legalize` rewrites a string literal that is a pattern to a chain of runtime comparisons (TGT7).

**Why.** Swift compares by canonical equivalence: `"\u{E9}" == "e\u{301}"` is `true` in Swift alone, and a map with both keys has one entry there. Kotlin and TypeScript order by UTF-16 unit: `"\u{FF5E}" < "\u{1F600}"` is `false` there and `true` on Rust and Swift. The POC golden file expects the scalar answers. Prices: Swift equality by bytes 0.86 to 0.90 times the native `==` for strings of about 30 bytes, about 9 ns against 1 ns for small equal strings; a Swift map with byte keys 0.59 to 1.33 times; order by scalar in TypeScript 1.5 to 2.0 times a sort with the native `<`. Swift matches a string literal in `switch` with `~=`, which is `==` by canonical equivalence; so Swift cannot print that pattern. `<` keeps its TypeScript spelling and gives another result for some strings, with no error; so the table of STD1 lists the difference. The other comparison operators, and `sort()` and `toSorted()` on a `string[]`, use the same order (VAL10, STD1 rule 4), so they are in the same group (`canoa-specs/survey/design-lead-rulings.md`, issues 17 and 22).

## STR6 — `Bytes`, the type of binary data [0.1] and [next]

`Bytes` is a prelude type: an immutable sequence of `u8`, stored as the native byte buffer (`Uint8Array`, `Vec<u8>`, `[UInt8]`, `ByteArray`). Every `std` function that takes or gives binary data uses `Bytes`.

- `s.bytes()` returns `Bytes`.
- `string.fromUtf8(bytes): string?`.
- `Bytes.from(xs: u8[])`, `bytes.toArray(): u8[]`, `bytes.length`, `bytes[i]`, `bytes.slice(a, b)`.

`u8[]` stays an ordinary array.

Builders, Base64 and hex functions: `std:bytes` **[next]**.

**Why.** Without it the type of binary data in 0.1 was `number[]` in TypeScript and a list of boxes in Kotlin (28 bytes for each element), and `std:http` would freeze that into `Request` and `Response`.

## STR7 — The text of a value (`Display`)

`print`, a template hole, `string(x)` and the message of `assertEqual` write this text.

- Numbers: NUM5.
- `bool`: `true`, `false`.
- `null`: `null`. A `T?` that holds a value has the text of that value at the same place: at the top level, or inside another value (`print(["a", null])` prints `["a", null]`).
- `string`: at the top level the text itself; inside another value in double quotes, with `\"`, `\\`, `\n`, `\r`, `\t`, and `\u{hex}` for the other code points below U+0020. The hex digits are lower case with no leading zero (`\u{1b}`).
- `char`: as a string of one scalar, also inside another value (`['a']` prints `["a"]`).
- `T[]` and tuple: `[1, 2, 3]`, `[]`.
- `Set<T>`: `Set [1, 2]` (decided, C-17); an empty set is `Set []`.
- `Map<K, V>`: `Map { "a": 1, "b": 2 }`, in iteration order (decided, C-17); an empty map is `Map {}`.
- `Error` (ERR5): `<name>: <message>`, the text of ECMAScript `Error.prototype.toString` (`Error: not found`); with an empty message, the name alone; with an empty name, the message alone. The text is the same inside another value, with no quotes.
- `Headers` (STD4): `Headers { "content-type": "text/html" }`, the names as stored, in insertion order; an empty `Headers` is `Headers {}`.
- Record: `{ name: "box", at: { x: 5, y: 6 } }`, fields in the order of the type (TYP2): the declaration order for a named record, and the order written in the type for an inline record type; `{}` when there is no field; a `null` field prints `name: null`.
- Enum: `Empty`, `Circle(1)`, `Rect(2, 3.5)`, `Ok("hi")`: the name, then the payload values in order. A raw-value enum prints its raw value as that value prints at the same place: inside another value a `string` raw value is in double quotes.

A function, a `Task`, a foreign type, `Bytes` and `TextWriter` have no text (compile error). The capability table of TYP7 says for each type whether it is `Display`.

`print(x)` writes the text of `x` and one line feed (U+000A) to standard output as UTF-8, on every target and every platform that has a standard output. A browser has none: there `print` writes the text with `console.log`, with no line feed (G9).

Under the start function `cn_main` (MOD3) the runtime may keep the bytes of `print` in a buffer of its own. The buffer never holds more than 65,536 bytes. It is empty whenever the isolate waits for an event (a timer, I/O, a native async call, another task): the runtime writes it out before the isolate waits. When standard output is a terminal, the runtime writes the buffer out at the end of each `print`, as C, Rust and Python do on a terminal; it tests for a terminal one time, when `cn_main` starts. Before each call of an `extern fn`, the runtime writes the buffer out when it holds bytes, so that the bytes of `print` come before what the host function writes. Standard output is also flushed when the program ends (ASY6), in `process.exit`, and before the line of a trap. In a library, ERR3 point 7 holds: the flush belongs to `cn_main` only, so without `cn_main` each `print` writes its bytes before it returns.

`print(x)` writes nothing before the whole text of `x` is built. `x` is an argument, so it is evaluated before the call (VAL12, point 1). So a trap while `x` is evaluated, or a call of `process.exit` there, writes no byte of the line. A `print` that runs while `x` is evaluated (in a function that `x` calls) writes its own line first. A flush while `x` is evaluated (before a trap line, in `process.exit`, before a call of an `extern fn`, or at the end of such an inner `print` on a terminal) writes only whole lines of other calls of `print`. A target that writes the parts of `x` one by one for speed (STR4) writes them into a buffer that only this call uses and that starts empty, never into the buffer that the runtime keeps under `cn_main`.

An error of the native write (a closed pipe, a full disk), also at a flush, is ignored: `print` never traps. A full pipe is not an error: the write waits until the reader takes the bytes, also where standard output is a pipe in non-blocking mode (`EAGAIN` on TypeScript). Under `cn_main` a write to a closed pipe never stops the process (ERR3, point 5). In a library the host owns `SIGPIPE`.

**Why.** This text is most of what the conformance suite compares, and draft 1 had no table. The forms for numbers, strings, arrays, records and enums are those of the POC golden files, so 38 ported programs keep their expected output. `Map` and `Set` are new; a map must not print like a record. An inline record prints its fields in the order written in the type, because a TypeScript developer expects the order written. The list of types with no text left out `Bytes` and `TextWriter`, and the capability table of TYP7 gives them no `Display`. Tasks can print after `main` returns (ASY6), and `process.exit` ends the program at once; a runtime with its own buffer loses bytes at these two ends, and G9 compares those bytes (`canoa-specs/survey/design-lead-rulings.md`, issues 6, 27, 30 and 34). A program that never ends, such as a server, could keep its output in the buffer with no bound, and a kill lost it. So the buffer has a size bound and is empty at each wait (ruling R1-013). A write error had no rule. On Swift a write to a closed pipe ended the process with status 141, and on Node and Bun standard output can be a pipe in non-blocking mode that answers `EAGAIN` while it is full: a runtime that ignored `EAGAIN` wrote 65,536 of 4,194,304 bytes (ruling R1-014). The list did not say how a held optional or a `string` raw value prints inside another value, how an `Error` with an empty name prints, or how an empty `Headers` prints (ruling R1-055). A buffer that waits for the isolate kept a line on a terminal while the program computed or blocked in a host function, and it put the bytes of a host function that writes to standard output before earlier lines of `print`. A terminal is read by a person, so a line goes out at once there; a pipe or a file keeps the buffer, where the speed matters (G2). The test before an `extern fn` is one length test for each call (lead decision L2). No decision said what `print` writes when a part of its argument traps or prints; only `../language/numbers-and-text.md`, section 13.2 said it (ruling R2-045). A runtime that wrote each part straight into its own buffer left half a line before the trap line, and it put the line of an inner `print` inside the outer line. On Swift the inner `print` also failed the run-time exclusivity check of that buffer ("Simultaneous accesses", swiftc 6.4.2). TypeScript evaluates the argument before the call, and the runtimes of Rust, Swift and Kotlin already build each line in a buffer of the call (ruling R5-019).
