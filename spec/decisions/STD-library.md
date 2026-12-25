# STD. Prelude and standard library

The chapter `../language/prelude-and-std.md` holds the normative text for every prelude and `std` name with its signature, for the table of TypeScript names, and for the JSON wire format.

## STD1 — The prelude and the table of TypeScript names

The prelude is small: `print`, `Math`, `assert`, `trap`, `Result`, `Task`, `TextWriter`, `Error`, `compare`, and the collection and text methods a TypeScript developer uses daily.

The prelude and `std` of 0.1 have exactly the names of the chapter `../language/prelude-and-std.md`. A name that is not a TypeScript name is there only when a decision names it (`xs.swap(i, j)`, `xs.count(f)`, `sortBy`, `Array.filled`, `s.splitOnce(t)`), or when a TypeScript developer looks for it (G4) and the chapter marks it as a chapter decision. The other names of the POC are not in 0.1: `insert`, `removeAt`, `zip`, `groupBy`, `sum`, `distinct`, `chunks`, `getOrPut`, `takeIf`, `memoize`, `checkedAdd` and `floorDiv`. They are not TypeScript names, so the table of TypeScript names has no row for them. The chapter names the form that serves each need (`xs.splice(i, 0, x)` for `insert`).

The prelude text (chapter `../language/prelude-and-std.md`) declares which parameters of function type a prelude function only calls. A lambda is a direct lambda only when it is written as an argument of such a parameter (VAL7).

**One table** in the chapter `../language/prelude-and-std.md` lists the names of TypeScript's `Array`, `string`, `Map`, `Set`, `Math`, `JSON`, `console`, `Number` and `Object`, with one state for each:

- **same**: same name, and the same result as TypeScript for every input of the Canoa type, or the type checker shows the difference.
- **same name, listed difference**: the result differs from TypeScript only on the inputs that the table prints.
- **renamed**: another result, so another name; the TypeScript name is a row of SYN14.
- **absent**: a row of SYN14 with the reason.

A trap is not a silent difference (G3). A name whose result differs from TypeScript only on inputs where Canoa traps (ERR2) has the state "same", and the table prints those inputs: `Math.floor(NaN)` traps, and `split` traps on a separator that is empty at run time (STR3). A wrap of a fixed-width type (NUM3) comes from the type of the result, so the type checker shows it: `Math.abs(x)` with `x: i32` gives `i32.MIN` for `i32.MIN`.

**Listed differences.** Four groups have the state "same name, listed difference":

- `sort()` and `toSorted()` with no comparator: Canoa orders by `compare` (rule 4), and TypeScript orders by the text of each element, unit by unit in UTF-16. The result can differ for every element type except `bool`; for `string` it can differ only on text with a scalar above U+FFFF. For example, `[10, 9, 1].sort()` gives 1, 9, 10 in Canoa and 1, 10, 9 in TypeScript.
- `includes`, `indexOf` and `lastIndexOf` of an array: Canoa compares with `==` (rule 7), and TypeScript compares an object by identity. The result can differ in two cases. The first is an element whose TypeScript form is an object or an array: a record, a tuple, an array, an enum with payload, a `Map`, a `Set`, `Bytes`, `Headers` or `Error`. The second is `includes` with a NaN: it is always `false` in Canoa, and `true` in TypeScript when the array holds a NaN.
- `at`, `slice`, `indexOf`, `lastIndexOf`, `padStart` and `padEnd` of a string, and `replaceAll` with an empty search text: Canoa counts scalars (STR2, STR3), and TypeScript counts UTF-16 units. The result can differ only on text with a scalar above U+FFFF.
- `<`, `<=`, `>` and `>=` on strings: Canoa orders by scalar (STR5), and TypeScript orders by UTF-16 unit. The result can differ only on text with a scalar above U+FFFF.

**Rules of the table:**

1. A search that can find nothing gives an optional: `find`, `at`, `indexOf`, `lastIndexOf`, `findIndex`. A comparison of `indexOf` with `-1` is a row of SYN14.
2. A negative position in `at` and `slice` counts from the end.
3. `sort()` and `reverse()` change a `let` in place; `toSorted()` and `toReversed()` give a new array.
4. `sort()` orders by `compare` (VAL10), ascending, and is stable on every target. Numbers sort by value. This order is a listed difference from TypeScript (the first group above). `sort(cmp)` takes a comparator that returns an `int`: negative, zero or positive. Which calls of the comparator happen is not fixed (G10 point 7). When the comparator is not a consistent order, the order of the result is not fixed either, and the sort may trap (G10 point 7). `sortBy(key)` orders by the `compare` of the key.
5. The callbacks of `map`, `filter`, `forEach`, `find`, `findIndex`, `some`, `every`, `flatMap` and `count` receive `(value, index)`; a lambda may leave the index out. The callback of `reduce` receives `(accumulator, value, index)`, and the comparator of `toSorted(cmp)` is the comparator of `sort(cmp)`. A function value that is not a lambda, a named function included, gets exactly the arguments of its own type at each of these parameters, at the comparator of `sort(cmp)`, and at every other parameter that the prelude text declares "only called": lowering wraps it in a lambda on every target, whatever its parameter count (TYP6).
6. An array has `entries()`.
7. `includes`, `indexOf`, `lastIndexOf` compare with Canoa `==`: by content, IEEE for floats. So a record is found by content, and `xs.includes(NaN)` is `false` (VAL10); both are listed differences from TypeScript (the second group above).
8. `push` returns `void`.
9. `xs.swap(i, j)` (VAL6) and `xs.count(f)` (VAL9) exist.
10. `Array.filled(n, value)` gives an array of `n` copies of `value`; a negative `n` is a trap (`invalid argument`). `Array(n).fill(v)` and `new Array(n)` are rows of SYN14 that name it.
11. `Math.random` is absent in 0.1; the row of SYN14 names `std:random` **[next]** (STD4).

**A chain of prelude combinators on one receiver is one node of the IR.**

- Rust prints one iterator chain and collects at most one time.
- Swift prints `lazy` when the chain ends in a reducer.
- A chain that ends in a reducer (`length`, `join`, `includes`, `some`, `every`, `find`, `reduce`, `count`, or a `for` over it) builds no list on Rust and Swift (5.4 times in the POC).
- TypeScript and Kotlin print the native calls.

The chain node exists only for speed. Its plain form is a call in place of the chain node, and the plain form lands first (ROAD, rule 4).

**Why.** G3 allows no silent false friend where one can be avoided. The four groups of listed differences keep the TypeScript name and give another result with no error. The state "same" was false for them, so a fourth state names them and the table prints the inputs. The first list named only numbers and NaN, but the default order and the search differ for more element types, and `replaceAll` with an empty search text counts scalars. A trap is not silent: it stops the program with its message (ERR2), so a trap alone keeps the state "same" (ruling R1-045). No rule said whether `Math.random` exists. If it existed, the closed list of G10 would need a point for it, so it is absent in 0.1. The class of a lambda that the error rules use is syntax: an edit inside a callee never creates an error in a caller (G11). No rule said whether the prelude has a name that is not a TypeScript name, such as the POC names `zip` and `sum`. G4 admits such a name only when a TypeScript developer looks for it (ruling R1-039). Evidence: `canoa-specs/survey/design-lead-rulings.md` (issues 1, 17 and 35).

## STD2 — Native implementation, proved by an equivalence test

Specify one time, implement natively on each target, prove with an equivalence test.

- A prelude or `std` function is an intrinsic that each emitter maps to the native function.
- The intrinsics are one `enum Intrinsic` in `canoa_ir`; each emitter matches it with no `_` arm, so a new intrinsic does not compile until four emitters print it. The chapter `../toolchain/ir.md` lists the intrinsics.
- A portable implementation in Canoa is the reference for the tests, not the shipped code.
- No digest, regex engine, big number or JSON parser written in the language when the target has one.
- A runtime function that replaces a native one works on the native code units (UTF-8 bytes in Rust and Swift, UTF-16 units in Kotlin and TypeScript), never on a list of `char`, and returns a part of its input where the target has one.

A part of the input is a native borrowed string (`&str` in Rust, `Substring` in Swift). It is not by itself a view of VAL4: the ownership pass reads the result as a new value unless the prelude marks the function `@view`. Rust and Swift build an owned string from the part where the target needs one. For a result that is not `@view`, that conversion builds the new value: it is not a copy of VAL9, and it has no reason.

## STD3 — JSON codecs and the wire format [0.1] and [next]

Codecs are derived by the compiler for every `Json` type (TYP7): `json.encode(value): string` and `json.decode<T>(text): Result<T, JsonError>`. On Rust and Swift the codec of a named `Json` type is in its declaring module, used or not; on TypeScript and Kotlin it is a private item of each module that uses it (TOOL2). The codec of a type that a declaration file declares (`Result`, `Bytes`, `Error`, `JsonError`, `json.Value` and the types of `std:http`) is in the runtime of each target, with the one exception of TGT6. A function type, a `Task` and an `extern type` have no codec; the error names the part. In 0.1 a `void` part has every capability except `Json`, so `json.encode` or `json.decode` of a type with a `void` part (`Result<void, E>`) is the error that names the part. A wire form of `void` (`Ok()` as `{"kind":"Ok"}`) is [next]. A record or an enum that has no finite value (a record that needs the type again, or an enum whose every variant needs it again, with no optional, array or `Map` in between) is not `Json` (TYP7). So `json.decode`, `request.json<T>()`, `response.json<T>()` and a type argument for `T extends Json` give the error of a missing capability, whose message says that the type has no finite value, and no target emits a codec for it.

**Types.** `JsonError = { message: string, path: string }`. `json.Value` is an enum of `std:json` for JSON of unknown shape (`Null`, `Bool`, `Number`, `String`, `Array`, `Object`).

**The wire format is part of the specification.** The table below gives it; the chapter `../language/prelude-and-std.md` holds it as normative text.

| Canoa | JSON |
| --- | --- |
| `bool`, `string` | `true` / `false`, string |
| `int`, `i8` to `i32`, `u8` to `u32` | number without fraction or exponent |
| `i64`, `u64` | string of decimal digits |
| `float`, `f32` | number by NUM5; NaN and the infinities encode as `null` |
| `char` | string of one scalar |
| `T?` | the value or `null`; a field of a record or of a payload whose value is `null` is left out, except a record field with a default other than `null` (decode rule 1); an element of an array, a tuple or a `Set`, and a value of a `Map`, is `null` |
| record | object; the fields of a named record in declaration order, the fields of an inline record type in the order written in the type (TYP2) |
| enum without payload | its name, or its raw value |
| enum with payload | object with `"kind"` first (the variant name), then the payload fields by name. A payload field cannot be named `kind`. Decode accepts `kind` at any position (decode rule 7). |
| `T[]`, `Set<T>`, tuple | array |
| `Map<string, V>` | object, keys in insertion order, on every target |
| `Map<K, V>`, other `K` | array of `[key, value]` pairs |
| `Bytes` | string, Base64 (RFC 4648, with padding) |
| `Headers` (STD4) | object (TYP7): one key for each name, as stored, in insertion order; each value a string |
| `Error` (ERR5) | object with `name`, then `message` |

**Decoding gives one result on four targets.**

1. A missing field is `null` for an optional field, the default for a field with a default, and `Err` otherwise. A field is optional when its type, with the type arguments put in, is optional (generic types, below). A missing field of an optional type with a default other than `null` (`x: int? = 5`) takes the default, as at a literal (VAL12, point 5). The writer writes such a field also when its value is `null` (`{"x":null}`), so the text decodes into the same value. A field `name?: T` has the default `null`, so the writer leaves it out when its value is `null`. An unknown field is ignored. For a duplicate key the last value wins; this holds also for two `[key, value]` pairs of a `Map<K, V>` with equal keys, and for two keys of `Headers` that differ only in case.
2. A whole-number field accepts a JSON number whose value, read as a `float`, is whole and in range: `1`, `1.0` and `1e3` are accepted; `1.5` and `9007199254740993` are `Err`; `-0` is 0. An `i64` or `u64` field accepts the string of the wire table: `-?[0-9]+` with no leading zero (except `0` itself) and in range; it also accepts a JSON number by the rule above.
3. A `float` field accepts every JSON number (`1e400` is `Infinity`). JSON `null` for a type that is not optional is `Err`.
4. The keys of a decoded `Map<string, V>` are in the ECMAScript order: first the keys that are the decimal text of a whole number from 0 to 2^32 - 2 without leading zeros, in rising numeric order; then the others in the order of their first occurrence in the text. A key that comes again keeps that place and takes its last value (rule 1). The members of `Headers` and of an object of `json.Value` take the same order. The Rust, Swift and Kotlin readers apply the same rule. Encoding writes the keys in insertion order (wire table), so a map that is decoded and encoded again keeps the order of the decode.
5. A string that the decoder reads and that holds half of a surrogate pair is `Err`. The decoder reads the value of the text with the type `T`. In an object it does not read an unknown member, and it does not read a member when a later member of that object has the same key (the same text after the escapes are read; rule 1). It reads every element of an array, so it reads every pair of a `Map<K, V>`. It reads both members of `Headers` whose names differ only in case.
6. The whole text must be JSON, also the values that the decoder does not read: text after the value, a trailing comma, a comment and a byte order mark are `Err`. An array or an object that the decoder reads at a depth above 512 is `Err`; the value of the text has depth 1.
7. The fields of an object are accepted in any order, also `kind`. The native readers (Rust, Swift, Kotlin) find `kind` with one skip pass over the object, then read the payload fields. The error of a missing field has the path of the field (`$.user.name`). Every error of the member `kind` has the path of `kind`: a missing `kind`, a `kind` that is not a string or that holds half of a surrogate pair, and a `kind` that names no variant (`unknown variant "Squre"` at `$.shape.kind`).
8. A text with several errors gives one error, the same on four targets. A text that is not JSON (rule 6) gives the error `invalid JSON`, whatever else is wrong. Otherwise the error is the first one in this order, depth first: the fields of a record or a payload in the order of the type (`kind` first; a missing field at its place); the elements of an array in index order, and for a tuple and for a pair of a `Map<K, V>` the number of elements before the elements; the members of a `Map<string, V>`, of `Headers` and of an object of `json.Value` in the order of rule 4. On one value the decoder checks its kind first, then rules 5 and 6, then the other rules.

**TypeScript, `json.encode`.** Three cases:

- The memory shape of the type is its wire shape (no type parameter of the enclosing declaration, `Map`, `Set`, `i64`, `u64`, `char`, `Bytes`, `Error`, `Headers`, `json.Value`, field of an optional type with a default other than `null`, `public` record type with an optional field, or `public` type with a field whose native name is not its Canoa name (MOD5) inside): `json.encode` is `JSON.stringify(value)`. This is the fast path. `JSON.stringify` already writes a NaN and the infinities as `null`, and `-0` as `0`.
- The type holds a `Map`, `Headers` or `json.Value`: the derived writer encodes the value. It is the same derived code as on the other targets, with a small text writer in the runtime. The value never goes through an object, so the keys of a `Map<string, V>`, the names of `Headers` and the keys of an object of `json.Value` stay in insertion order. A type that holds a type parameter of the enclosing declaration takes the path of the generic text writer (`Text`), because it is the one path that is right for every type argument: on the `Value` path a `Map` argument would lose the order of its keys. Lowering chooses the path at each call, from the type with its type arguments put in.
- Every other type: a generated function converts the parts that differ. This is the `Value` path.

**TypeScript, `json.decode`.** `json.decode` is `JSON.parse`, then one generated function for the type that checks every value that it reads and builds every record again with its literal (one object shape, `null` becomes `undefined`, unknown keys are dropped; 1.04 to 1.09 of the time of `JSON.parse` alone, and later reads are up to 1.51 times faster). A `SyntaxError` of `JSON.parse` is the error of a text that is not JSON (rule 6). The generated function tests each string that it reads with `isWellFormed()` (rule 5). It needs no such test when the text holds no escape `\u` whose first hex digit is `d` or `D`. It tests the depth of each array and object that it reads (rule 6). It needs no such test for a type that cannot reach a depth above 512. With these tests a decode took 1.09 to 1.22 of the time of `JSON.parse` alone (Node 26, Bun 1.4).

**Rust, Swift, Kotlin:** a typed writer and reader with no reflection and no proc macro. The derived code is IR (TOOL2); it calls a native writer and reader of the runtime (`writeQuoted`, `writeInt`, `expectKey`, `readString`, `readInt`), and no loop over characters comes from the IR. The reader makes one pass and gives the error of rule 8:

- After an error it returns plain values and reads on to the end of the text. So a text that is not JSON gives `invalid JSON` also after another error.
- It keeps the result of each field and member until its object ends. A later member with the same key replaces the result of the earlier one, also an error (rule 1). At the end of the object the error is the first in the order of rule 8.
- After an error it still reads each member of an enclosing object with its type, because a later member can replace the member with the error or hold an error that comes first.
- Inside an array it may skip the elements after the first element with an error, with a check of the grammar only, because index order is text order. It still counts them for a tuple and for a pair of a `Map<K, V>`.
- The skip pass of rule 7 gives the value of the last member `kind` (rule 1).
- It skips an unknown member with a check of the grammar only, without recursion and with no limit of depth, as `JSON.parse` does. An array or an object that it reads at a depth above 512 gives the error of rule 6, and the reader skips the rest of that value in the same way.

**Generic types.** A generic record or enum has the wire form of the type with its type arguments put in. With `type Box<T> = { value: T }`, the `Box<int?>` value `{ value: null }` is written `{}`, and both `{}` and `{"value":null}` decode into it. As `Box<int>`, `{}` is the error `missing field` and `{"value":null}` is `expected a number, found null`, both at `$.value`. `Ok(null)` of `Result<int?, string>` is `{"kind":"Ok"}`. A field whose type is a generic type with a type parameter in it (`Box<T>`, `T[]`, `Map<string, T>`, a tuple) is an ordinary field: it is optional only when its type is written optional. The codec of that type handles the `T` inside: the field `value` of `Box<T>` by this paragraph, and an element of `T[]` or a value of `Map<string, T>` by the row `T?`. Only a field whose type is a type parameter has code of its own, and that code is the same for every type parameter. For a type parameter that cannot be bound to an optional type (TYP4), the value is never `null`, so the result is that of an ordinary field. The code:

- The writer writes the field only when its value is not `null`. TypeScript tests `x.value !== undefined`, and Kotlin `x.value != null`. Rust calls `x.value.cn_is_null()`, a member of the runtime trait of the `Json` bound: `false` by default, `self.is_none()` in the impl for `Option`. Swift reads `x.value.cnIsNull`, a member of the runtime protocol of the `Json` bound: `false` by default, `self == nil` in the conformance of `Optional`. The members have the reserved prefix (ID3, MOD5), so no user field or method takes their place.
- The reader keeps a `bool` for "the key was read". When the key is missing, it reads the field from an absent member, which holds no text: the reader of an optional type gives `null`, and every other reader gives `missing field` at the path of the field. The plain value of a type parameter, which a reader returns after an error, comes from such a read, and its error is dropped.
- The reader keeps the value in a local of the type `T?`. It takes the value out with `v!` on TypeScript and Swift, `v.unwrap()` on Rust and `v as T` on Kotlin. A value of `T` can itself be `null`, and Kotlin `v!!` throws on it.

No hidden parameter, bound or type test is added, so native signatures do not change (TYP13, MOD2, FFI9). The conformance suite has a run case with these results (TEST1).

**Why.** A JavaScript object puts keys like `"10"` and `"2"` first, in numeric order. An encoder that goes through an object writes such a map in another order on TypeScript than on the other targets, so the TypeScript encoder writes the text of a map itself. A typed reader that makes one pass needs `kind` before the payload. Without rule 7, the text `{"radius": 2, "kind": "Circle"}` decoded on TypeScript and failed on the three other targets. A TypeScript developer expects `json.encode({ name, age })` to write `name` first. With the fields of an inline record ordered by name, golden files, signed payloads and API output differed from the TypeScript version of the same code, and nothing warned. Rules 5 and 6 apply to the values that the decoder reads. `JSON.parse` keeps no trace of the earlier value of a repeated key, so TypeScript can check the rest of the text only with a scan of its own. With the walk, such a scan took 1.37 to 1.76 of the time of `JSON.parse` alone on texts of 160 kB to 190 kB (Node 26, Bun 1.4), against the decode budget 1.5 of TEST4. The checks of the values that the walk reads took 1.09 to 1.22. A string that the decoder does not read never enters the program, so STR1 holds (ruling R1-058). Without rule 8, a text with two errors gave one error on TypeScript, which walks the parsed value in the order of the type, and another on the native readers, which read in the order of the text (ruling R1-059). `Error` is opaque, and `JSON.stringify` writes only the own enumerable properties of an object, in the order in which they were set (`{}` for a native `Error`). So a type that holds an `Error` leaves the fast path. Through an object a key that is a whole number comes first, so the names of `Headers` and the keys of `json.Value` go through the derived writer, as a `Map` does (ruling R1-066). A generic type gave two results. The reader kept each field in a local of the type `T?` and read `null` there as "no value". With `T` = `int?`, a `null` that it read is `null` in that local on TypeScript and Kotlin, and `Some(None)` and `.some(nil)` on Rust and Swift. So `{"value":null}` as `Box<int?>` gave `missing field` on TypeScript and Kotlin and `null` on Rust and Swift. The writer left out only a field whose declared type is optional, so `{ value: null }` gave `{}` through `JSON.stringify` and `{"value":null}` on the other paths, and `json.decode` failed on the text that `json.encode` wrote. The type with its arguments put in is what `JSON.stringify` does with a field that is `undefined`, so the fast path stays. Without the `bool`, a reader that reads the absent member before the keys took 1.14 to 1.19 times the time of the reader with it on 1000 records `Box<User>` (Node 26.14.0, Bun 1.4.5), and 1.48 to 1.52 times `JSON.parse` alone on Bun. The reader with the `bool` took 1.17 to 1.19 times `JSON.parse` alone on Node and 1.25 to 1.29 on Bun, under the decode budget 1.5 of TEST4. In Swift a protocol member without the reserved prefix took a user field of the same name as its witness: `Flag(isNull: true)` was written as `null`. A rule that makes an optional type argument of a codec an error loses `Result<User?, E>`, and it leaves the plain value of a type parameter open on Rust and Swift (ruling R4-002). A TypeScript host may leave out the key of an optional field of a `public` record type (TGT2). A key that Canoa code sets later comes last, so `JSON.stringify` wrote such a record in another order than the other targets (Node 26.14.0). So a type that holds such a record type leaves the fast path (ruling R5-040). The readers gave an unknown `kind` the path of its object on Swift and TypeScript, and the path of `kind` on Rust and Kotlin. The IR had no operation for the path of a member, so a missing field got the path of its object (ruling R5-045). Evidence: `canoa-specs/survey/design-lead-rulings.md` (issues 15, 29 and 30); `canoa-specs/survey/critique-performance.md` (E15 for the decode times, E20 for what `JSON.stringify` and `JSON.parse` do).

## STD4 — The `std` modules and their targets [0.1], [next], [later] and [no]

(decided, C-6) `std` modules of **[0.1]**, each with the targets it exists on:

- `std:json` (STD3): four targets.
- `std:time`: `now(): int` (milliseconds since 1970), `monotonic(): float` (milliseconds), `async sleep(ms: int)`: four targets.
- `std:env`: `get(name): string?`: Rust, Swift, Kotlin, and TypeScript on a server platform. A server platform is one of the TypeScript platforms `node`, `bun` and `deno` (SYN13). For a `ts` target with the platform `browser`, a use is legal only inside `#if (node || bun || deno)`; such code runs in the Vite environment `server`, whose platform is `serverPlatform` (PRJ1, TOOL10).
- `std:process`: `exit(code: int): never`, `args(): string[]`: the same targets as `std:env`.
- `std:html`: `escape(text): string`: four targets. Like every function that returns `string`, it has an append form on Rust, Swift and Kotlin (STR4).
- `std:http`: the types on four targets, the client (`fetch`) on TypeScript only, the server (`serve`) on Rust only. The three parts are below.

The clocks, the environment, the arguments and the network give values that enter from outside the program (G10, point 11).

**`env.get`.** `get(name)` gives `null` when the variable is not set, and for a name that is empty or holds `=` or U+0000. The test of the name comes first on every target. `get` gives every other value as a `string`, also a value that is not valid text. Each invalid sequence becomes U+FFFD, so the string is well formed (STR1). Bytes that are not UTF-8 are invalid, and so is an unpaired surrogate in a value on Windows. Rust reads the value with `std::env::var_os` and `to_string_lossy`, as it reads the arguments. The platform decides how many U+FFFD replace one invalid sequence. Two platforms differ more. The JVM decodes the environment when it starts, with the charset of the locale: under the locale `C` or `POSIX` each byte above 0x7F becomes U+FFFD, also in valid text. Deno refuses such a value, so there `get` gives `null`. The target chapters name these results. When the platform refuses the access (Deno without `--allow-env`), the native exception is the trap `foreign exception` (ERR2, ERR5).

**`process.exit`.** `exit(code)` with a code outside 0 to 255 is the trap `conversion out of range` (ERR2). `exit` flushes standard output (STR7), ends the program at once, and abandons the tasks that are alive (ASY6).

**`std:http` types**, four targets:

- `Request = { method: string, path: string, query: string, headers: Headers, body: Bytes }`
- `Response = { status: int, headers: Headers, body: Bytes }`
- `Headers`: names compare without case. `Headers(entries)` builds one. It has `get`, `set` and `entries()`; `entries()` gives the entries in insertion order. Its capabilities are in the table of TYP7. Details: `Headers(entries: [string, string][])`; `get(name): string?`; a name occurs at most one time, and a header that repeats (`Set-Cookie`) is [next]; `set` of a present name keeps its position and its first spelling and replaces the value.
- `HttpError = { kind: HttpErrorKind, message: string }`, with `enum HttpErrorKind { Network, Timeout, InvalidUrl }`. A response with any status, also 4xx and 5xx, is `Ok(Response)`, as with the platform `fetch`.
- `Response.text(status, text)`, `Response.html(status, text)`, `Response.json(status, value)`
- `request.text(): string?`, `request.json<T>(): Result<T, JsonError>`, `response.text(): string?`, `response.json<T>(): Result<T, JsonError>`. `text()` is the body as text, or `null` when the body is not UTF-8. `json<T>()` decodes the body text with `json.decode<T>`; a body that is not UTF-8 is `Err`.
- `Response.text` and `response.text()` have one name, and so do `Response.json` and `response.json()`, as `Response.json` and `response.json()` do in the Fetch API. The call form chooses (SYN12): `http.Response.text(200, s)` is the static function, and `response.text()` is the method.

The chapter `../language/prelude-and-std.md` holds the signature of each of these names.

**`std:http` client:** `async fetch(options): Result<Response, HttpError>` with `options = { url: string, method?: string, headers?: Headers, body?: Bytes, timeoutMs?: int }`; **TypeScript only in 0.1** (the platform `fetch`).

**`std:http` server:** `async serve(options, handler): Result<void, HttpError>` with `options = { port: int, host?: string, maxBodyBytes?: int }` and `handler: async (request: Request) => Response`; **Rust only in 0.1**, in the Rust runtime: hyper on one current-thread tokio runtime (ASY3).

- When the server cannot listen on the host and the port (the port is in use, no permission, a host that does not resolve), `serve` returns `Err` with the kind `Network`.
- Otherwise `serve` serves until the program ends. In 0.1 it never returns `Ok`.
- A port outside 0 to 65535 is the trap `conversion out of range` (ERR2).
- Bodies are buffered. A body above `maxBodyBytes` (default 2 MiB) answers 413, and a client that is silent for 30 seconds loses its connection (O24).
- A trap in a handler answers 500, and the server continues (ERR3).
- No streaming, no WebSocket, no TLS.
- On the other targets the handler has the same function type, `async (request: Request) => Response`, and hand-written host code serves it. In 0.1 no type of a `std` module crosses the boundary (FFI9, rule 6), so the host code calls a `public` function of the project that takes and returns `public` types and calls the handler.

Lab L3 (the Rust server) is the first task of M5 (ROAD). Its written result confirms this rule or changes it.

**[next]:**

- `std:http`: `serve` on TypeScript (Node, Bun, Deno), as the first item (C-6); then `serve` on Swift and Kotlin; `fetch` on the native targets; a server on several isolates (ASY4); streaming.
- `std:fs`; `std:regex`; `std:bytes`; `std:crypto`, with `randomUUID()` for a UUID, the name of the Web Crypto API (G3); `std:async`; `std:random` (STD1, rule 11). `std:random` has no UUID.
- `std:io`: standard input read by lines, and output with no line feed; on the targets of `std:env`; a read of standard input first writes out the buffer of `print` (STR7).
- The types of `std` modules at the boundary (FFI9, rule 6): their native names on each target, and a row for `Headers`.
- Calendars and time zones.

**[later]:** `std:collections` (a deque, a heap and a sorted map), `std:bigint` (whole numbers of any size) and `std:decimal` (decimal numbers). Each uses the native type where the target has one, and a type of the runtime where it has none (STD2).

**[no]:** `std:math`; `Math` stays in the prelude until a function needs a module.

A use of a module on a configured target where it does not exist is an error of `canoa check` (not of the build).

**Why.** C-6: the answer 500 after a trap and the thread rule belong to code that Canoa owns. A benchmark needs one fixed host. A novice writes a server with no native file. `fetch` on Rust, Swift and Kotlin is three HTTP clients with TLS, and no example needs more than one host-form `extern async fn`. `std:fs` was [0.1] in draft 1 and is [next] now: no example needs it. The rulings also closed three gaps: `exit` had no rule for a code outside 0 to 255, `HttpError` had no definition, and `Headers` had no constructor, no methods and no order. `serve` had no result, so a port in use had no value. It is `Err` with the kind `Network`, as a failure of `fetch` is (ERR1; ruling R1-016). No stage named `std:io`, `std:collections`, `std:bigint`, `std:decimal` or a UUID. A command-line program reads standard input, so `std:io` is [next]. TypeScript has no deque, heap, sorted map or decimal type, and Rust and Swift have no native big integer, so these wait for a use case. A TypeScript developer gets a UUID from `crypto.randomUUID()`. A client had no reader for the body of a `Response`, while a server had `request.text()` and `request.json<T>()`. The shared code of TEST5 reads responses on four targets (ruling R1-057). `env.get` gave `null` for a value that is not valid text. Node 26.14.0, Bun 1.4.5 and the JVM decode the environment before the runtime sees it, so that rule could not hold on TypeScript and Kotlin. On Linux, Rust (`var_os` with `to_string_lossy`), Swift (`String(cString:)`), Node and Bun gave the same text for eight invalid byte sequences: each maximal invalid part became one U+FFFD. OpenJDK 25.0.5.1 gave one U+FFFD for an encoded surrogate (`ED A0 80`), where the others gave three. Under the locale `C` it read `é` as two U+FFFD. Deno 2.9.9 throws `InvalidData` for such a value. The test of the name is needed: with the variable `A` set to `B=x`, Rust, Swift and Node gave `x` for the name `A=B` (ruling R5-044). Evidence: `canoa-specs/survey/critique-synthesis.md` (C-6); `canoa-specs/survey/critique-scope-roadmap.md` (STD4); `canoa-specs/survey/design-lead-rulings.md` (C-6, issues 27, 34 and 40).
