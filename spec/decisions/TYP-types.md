# TYP. Types

The chapter `../language/types-and-checking.md` holds the rules of this area in full: names, types, inference, narrowing, generics and capabilities. "C-n" names an item of the design lead rulings (`canoa-specs/survey/design-lead-rulings.md`).

## TYP1 — Primitive and prelude types

Primitive types: `bool`, `int`, `float`, the fixed-width numbers of NUM3, `char`, `string`, `void`, `never`.

Prelude types: `Bytes` (STR6), `Result` (TYP3), `Error` (ERR5), `Task` (ASY1), `TextWriter` (STR4).

## TYP2 — Records

`type Point = { x: float, y: float }`. A named record type is nominal. A record literal takes its type from the expected type, so construction needs no type name.

A field can be optional (`name?: string`, absent is `null`) and can have a default (`size: int = 14`); a literal may leave out such a field.

**Inline record types.** A record literal with no expected type and no spread has an inline record type, with the fields in the order written: `const p = { x: 1, y: 2 }` is a `{ x: int, y: int }`. A record literal with a spread follows the paragraph **Spreads**. An inline record type is legal in a signature. The exception is a `public` signature: there it is an error, and the fix declares a `public type` (FFI9, rule 6).

**Order of the fields.** The order of the fields is part of an inline record type. Text, JSON, comparison and the native layout use the order written in the type. A literal takes the order of its expected type. Two inline record types are the same type when they have the same field names with the same types, in the same order. Two inline record types with the same fields in another order are two types: where one is expected and the other is found, the error gives the fix (reorder the fields). A named record uses its declaration order.

**Inline and named.** An inline record never becomes a named record by itself: where a named record is expected and an inline record is found, the error says "Write the type where it is made: `const todo: Todo = { ... }`", and the fix adds the type. Conversion between two named records is explicit (`{ ...a }`).

**Spreads.** In a record literal, `...a` takes fields of the record `a` by name. With an expected record type (or its optional), a spread gives each field of that type that `a` has, and each such field must fit; the fields of `a` that the type lacks are not copied. The entries apply in the order written, so a later entry replaces an earlier one. A written field that a later spread gives again is an error. With no expected type, a literal whose spreads all have one record type, and whose written fields are fields of that type, has that type: `const next = { ...todo, done: true }` is a `Todo`. Any other literal with a spread and no expected type is an error that asks for the type.

**Why.** With the fields in the order of the names, `json.encode({ name, age })` wrote `age` first, and `print({ b: 1, a: 2 })` printed `{ a: 2, b: 1 }`. A TypeScript developer expects the order written, and nothing warned. Golden files, signed payloads and API output differed from the TypeScript version of the same code. An inline record type in a `public` signature would show a generated name (`CnRec_x_y<A, B>`, PRJ7) in the native API. Spreads: a TypeScript spread copies every field of the object, also the fields that the expected type lacks, and `JSON.stringify` then writes them. A written field before a spread of the same field is lost; `tsc` reports this only for a required field (TS2783). A Canoa record holds every field, also an absent optional one (TGT2), so the error covers optional fields too.

## TYP3 — Enums

The `enum` declaration and the variant forms are in SYN5. Payload fields have names and are read by name after narrowing (`shape.radius`).

**Change in place.** After narrowing to one variant, a payload field of a `let` place or of an `&` place can be assigned and changed in place (`doc.draft.lines.push(line)`). A pattern binding is read-only. The variant changes only when the whole value is assigned. A tuple is replaced as a whole.

Enums can be generic. `Result<T, E>` is the prelude enum `{ Ok(value: T), Err(error: E) }`.

**Mapping of a payload change:**

- Rust: a `&mut` binding.
- Swift: "bind, empty the place, change, store back". To empty the place, the emitter adds one hidden case with no payload (`cnMoved`) to an enum whose payload changes in place. No Canoa code sees the hidden case. A `public` enum gets no hidden case: there the change copies, with the reason "Swift payload" (TGT4, VAL9). Which enums get the hidden case is decided by the declaring module alone (TGT4).
- Kotlin: `var` payload fields.
- TypeScript: a plain write.

For an enum whose type is shared (VAL3) TypeScript and Kotlin print the change as a replacement of the whole value.

**Why.** With "replaced as a whole", a state machine in a field of a larger state copied its payload at every step: 245 µs against 0.05 µs for one event on a payload of 10,000 lines (`canoa/labs/ownership-model/README.md`, section 5.4; measured on four targets, section P2.4). The hidden case: in Swift "empty the place" needs a cheap value of the enum type. An enum whose variants all have payloads has none, and `consume` does not work on a field of a struct. Without the hidden case Swift copies the payload at every change: 67 µs in place of 0.01 µs for one event (the same file, section P2.2).

## TYP4 — Optional [0.1] and [next]

`T?` with the one absent value `null`. No `undefined`. No nested optional: `T??` is an error.

**One `null`, also in generic code:** a type parameter that the signature of a generic declaration writes as `T?` (in a parameter, in the result, or in a field of a generic type) cannot be bound to an optional type; the error is at the use and names the `T?`. A type parameter that the signature passes to such a type parameter of a generic type counts as written `T?` (`fn f<T>(b: Box<T>)` with `type Box<X> = { value: X? }`). A type parameter **can be bound to an optional type** when it is neither written `T?` nor counted as written `T?`, and its constraint names neither `Hashable` nor `Comparable` (no optional type has them, TYP7). Inside a generic body, `T?` can be written only for a type parameter that cannot be bound to an optional type. Inside a generic body, a type parameter `U` of the enclosing declaration that can be bound to an optional type is never the type argument, written or inferred, of a type parameter written `T?`. That error is also at the use; the fix writes `U?` in the signature of the enclosing declaration. So the rule reads signatures only.

**Collections.** The built-in collections accept optional elements and values. Every member of `Array`, `Map` and `Set` that returns `T?` or `V?` (`at`, `first`, `last`, `find`, `findLast`, `pop`, `shift`, `min`, `max`, `get`) then returns one `null` for "absent" and for "a null element"; `has`, `length` and `indexOf` tell the two apart. On an optional element or value type `X?`, such a member returns `X?`. The rules above for a type parameter written `T?` do not apply to these members. Where the element or value type is an optional type, Swift and Rust flatten at these calls. `Result<int?, E>` stays legal.

**An optional of a type parameter.** Inside a generic body, no value of the type `U?` is used when `U` is a type parameter of the enclosing declaration that can be bound to an optional type. Each form that would give such a value is an error at that form: a member of the list above on a collection whose element or value type is `U` (`xs.first()` on a `U[]`, `m.get(k)` on a `Map<K, U>`); an optional chain whose last part has the type `U` (`b?.value`); a `U` and `null` joined into one type (`c ? u : null`, `[u, null]`). The fix writes `U?` in the signature of the enclosing declaration. Such a form is legal when its value is dropped: by a call statement (`stack.pop()`), by `_ = e`, or as the expression body of a lambda whose result type is `void`. So no generic body reads a value with two `null`s, and Swift and Rust need no flatten in generic code. These forms become legal in **[next]**, with a flatten in Swift and Rust.

**A test of `null` on a type parameter.** Inside a generic body, no value whose type is a type parameter `U` of the enclosing declaration that can be bound to an optional type is tested for `null`. Each such test is an error at its operator or pattern. With `u` any expression of the type `U`, the tests are: `u == null` and `u != null` (also with `null` first); `u ?? b` with any `b` (also `u ?? return`); `u!`; `p ??= e` where the declared type of the place `p` is `U`; the pattern `null` where the matched type is `U`. The fix writes `U?` in the signature of the enclosing declaration, at the type that gives the value (`u: U?`, `xs: U?[]`). For `u!` outside an optional chain, removing the `!` also fixes it: TypeScript erases `!`, so `u` keeps the meaning of the TypeScript text. A test decides which code runs, so the error stays when the value is dropped (`_ = u ?? trap("no value")`). A type parameter that cannot be bound to an optional type is never `null`, and these tests on its values keep the rules of a type that is not optional. `u?.name` needs no rule: in 0.1 a type parameter has no member, no index and no call. A TypeScript native default tests its parameter for `undefined`, so TypeScript passes the default of a parameter whose type is a type parameter at the call (TGT2, `null` rule 4). So no target tests a value of a type parameter for `null` in 0.1, except the writer of the derived JSON codec (STD3). These tests become legal in **[next]**, with the mechanism of the flatten, which lets Swift and Rust test a value of `U` for `null`.

**A type parameter as an element type.** Generated code that depends on "the element type holds no `null`" treats every type parameter as an optional type (ERR4; TGT2, `null` rules 5 and 6). For the same reason, the derived JSON codec never reads `null` as "no value" in a field whose type is a type parameter: its writer tests the value of the field, and its reader keeps a flag for a key that it read (STD3).

**Why.** `first([null, 1]) == null` was `false` on Swift and Rust and `true` on TypeScript and Kotlin. In a generic function the element type is `T`, and `T` can be `int?`: with the TypeScript check `xs[i] ?? cn_indexTrap()` a stored `null` trapped as "index out of range". The body rule: with `fn wrap<T>(x: T): T?`, the call `wrap(u)` in `fn g<U>(u: U)` bound `T` to `int?` when `g` got an `int?`; for a `null` `u`, `wrap(u) == null` was `false` on Swift and Rust and `true` on TypeScript and Kotlin. A type parameter passed to `Box<X>` reached a `T?` through the field in the same way. The list of members left out `findLast` and `shift`, which return `T?` too. An optional of a type parameter: with `U` = `int?` and `xs` = `[null]`, `xs.first() ?? d` in `fn firstOr<U>(xs: U[], d: U): U` gave `null` on Swift and Rust and `d` on TypeScript and Kotlin, and `c ? u : null` and `b?.value` split in the same way. A flatten in generic code needs a mechanism that 0.1 does not have: a Swift function type cannot conform to a protocol, a hidden function changes native signatures (MOD2, FFI9) and meets ASY3, a test of `U.self` breaks TYP13, and a Rust trait needs an impl for every `extern type` (R3-001). No optional type is `Hashable` or `Comparable` (TYP7), so a type parameter whose constraint names one of them is never optional, and `xs.max()` on a `T[]` with `T extends Comparable` stays legal. A test of `null` on a type parameter: `return u ?? d` in `fn f<U>(u: U, d: U): U` was lowered as `return u`, with the warning that `u` is never `null`. With `U` = `int?`, `f(null, 7)` gave `null` on the four targets. TypeScript gives `7` for the same text, and Kotlin gives `7` for `u ?: d`. A dropped test also decides which code runs: with a `null` `u`, `_ = u ?? trap("no value")` went on in Canoa, and TypeScript and Kotlin stop with the trap. Swift warns on `??`, on `== nil` and on the pattern `nil` with a value of `U`, and `-warnings-as-errors` makes these warnings errors. Swift gives `nil` for `??` and `false` for the tests, and it rejects `u!`. Rust has no such test. So a test needs the mechanism of the flatten, and G3 allows an error here, not a warning. `u!` is an error too: Canoa traps on `null` where TypeScript erases `!`, so a `u!` that did nothing in 0.1 would trap in [next]. A TypeScript native default also runs for an explicit `undefined`: `keep<int?>(null)` with `fn keep<U>(u: U = trap("no value")): U` trapped on TypeScript and gave `null` on the other targets (R4-001).

## TYP5 — Collections [0.1] and [next]

`T[]` (growable array, at most 2^31 - 1 elements), `Map<K, V>`, `Set<T>`, tuples `[A, B]`.

**Tuple elements:** `pair[k]` reads element `k` of a tuple when `k` is an `int` literal from 0 to the number of elements minus 1. Its type is the type of that element, and the read never traps. For a move it is a tuple element, not an index (VAL4). It is never part of a narrowing path (TYP9). Any other index on a tuple is an error, and the fix writes a tuple pattern (`const [name, count] = pair`). An element is never assigned: a tuple is replaced as a whole (TYP3).

**Size limit:** the Rust, Swift and TypeScript runtimes test the length in the growth path of an array, `Bytes`, `Map` and `Set`, and stop the process at 2^31 elements (G10, point 8).

**Keys in 0.1:** a key of a `Map` and an element of a `Set` is `bool`, `int`, a fixed-width whole number, `char`, `string` or an enum without payload (the `Hashable` types of TYP7). A record, tuple, array, optional or enum with payload as a key is [next], with a generated key function and a benchmark. A derived hash comes with these keys. A `float` is never a key. So the native `Map` and `Set` of TypeScript are correct for every legal key. There is no `hash()` in portable code.

**Order:** iteration is in the order of first insertion. Setting a value for a present key keeps its position. A key that is deleted and inserted again goes to the end. `delete` is O(1) amortized on every target (the Rust and Swift runtime maps mark holes and never shift). Changing a collection inside a loop over it is defined: the loop sees the content from before the loop (VAL4).

**Construction:** `const xs: int[] = []`, `Map<string, int>()`, `Set<int>()`; with an expected type the type arguments can be left out (`let seen: Set<int> = Set()`); `Map([["a", 1], ["b", 2]])` and `Set([1, 2])` build from entries; `Array.filled(n, value)` builds an array of `n` equal values (STD1). `[]` with no expected type is an error.

**Methods of a `Map`:** a `Map` has `get(k)` (gives `V?`), `set(k, v)`, `has(k)`, `delete(k)`, `size`, `keys()`, `values()`, `entries()`; `map[k]` is an error that names `get` and `set`.

**Change of a value inside a `Map`:** on a `let` or `&` map, `m.get(k)!` is a place that can change (`m.get(k)!.push(x)`, `m.get(k)!.n += 1`); an absent key is the trap `null value`. Mapping: `get_mut` in Rust, the `_modify` accessor of `CnMap` in Swift, the object in TypeScript and Kotlin (a store-back for a shared type). An assignment through `find`, `first`, `last` or `at` is the error X6 (VAL13).

**Literals:** without an expected type, an array literal whose element types are equal after the implicit conversions `int` to `float`, `T` to `T?` and `null` to `T?` (TYP8) is an array of that type, whatever the order of the elements (`[null, 1]` and `[1, null]` are both `int?[]`). Otherwise it is a tuple, and a use of it as an array says so.

**Why.** The size limit: NUM1 leaves out overflow checks with the proof that an array length is 0 to 2^31 - 1 and an index is 0 to 2^31 - 2. Rust, Swift and JavaScript arrays can pass 2^31 - 1 elements. If the process went on, the proof would be false, and arithmetic with no check would give a wrong value in silence. The keys: a native `Map` compares a record key by identity, and a `float` key has NaN, so the key types are a list (`canoa-specs/survey/critique-synthesis.md`, ruling E on TYP5). Draft 1 derived a hash for every type (VAL10); with the key types of 0.1 no key needs a derived hash. The place inside a `Map`: `groups.get(k)!.push(x)` is the usual TypeScript line. With get, change, `set` as the only form, each push copied the list, and grouping was quadratic. The tuple read: `pair[0]` has the meaning of TypeScript, so it keeps the spelling (G3). The POC read it as a field (`canoa-specs/survey/poc-impl-checker.md`, section 7). Each target reads a constant element natively: `t[0]` in TypeScript, `t.0` in Rust, a field of `CnTuple2` in Swift and Kotlin (TGT2 to TGT5).

## TYP6 — Function types

`(a: A, b: B) => R` and `async (a: A) => R`. Parameter names are required, as in TypeScript (`(int) => int` gives the fix). A function type has no `&` parameter, no default (so no `name?: T`) and no rest parameter. A function value has no equality.

A lambda or a function with fewer parameters fits a function type with more; the extra arguments are dropped (the TypeScript rule, NS 54).

A function value gets exactly the arguments of its own type. A lambda may have fewer parameters than its function type, and it needs no wrap. Lowering wraps every function value that is not a lambda in a lambda, on every target, at two kinds of places:

- a place where a function type with more parameters is expected;
- the argument of a parameter that the prelude text declares "only called" (STD1), whatever the parameter count of the value.

The wrap has the parameters of the expected function type. Its body calls the value with the first parameters, as many as the value takes. The value is evaluated one time, where it stands (VAL12). A named function that needs an adapter (VAL5, TYP13) gets one lambda: its adapter, with the parameters of the expected function type. For the call class of MOD7, which VAL6, VAL8 and ASY3 use, a call that passes a wrap or an adapter passes the function value, not a lambda written at the call.

**Why.** NS 54 is a decision of the POC (`canoa-specs/survey/poc-spec-decisions.md`). Draft 2 gave the wrap to the TypeScript emitter, for a list of callbacks (issue 39). A printer has no rewriting code (TGT7), so lowering writes the wrap, from the types and the prelude text. Rust, Swift and Kotlin reject a function with fewer parameters where a function type with more is expected (E0593 in rustc 1.100.1; Swift 6.4.2; Kotlin 2.4.10). So every such place needs a wrap, not only a callback. At the same count, their native callbacks with an index have another shape: one tuple in Rust and Swift, the index first in Kotlin. So a printer needs a lambda at every parameter that the prelude only calls. A native TypeScript callback passes more arguments than its Canoa type: the array to the callback of an array method, the map to `Map.forEach`, and the value again and the set to `Set.forEach`. A host function (FFI2) can read them: its check line accepts an optional or a rest parameter. A foreign function that becomes a Canoa function value (FFI5a) can read them too. With no wrap, `[10, 11].map(fmt)` with the host `fmt(n, radix?)` of `extern fn fmt(n: int): string` throws a `RangeError` on Node 26. A host `log` that forwards to `console.log` prints each element of a set two times, followed by the set. A host function whose optional parameter has another type makes the generated call an error of `tsc` (TS2345 in tsc 7.0.2). A direct lambda costs nothing on Rust and Swift. The wrap keeps the call class of the source. In `xs.sortBy(peek)`, with `peek` a lambda value that reads the shared variable `xs`, VAL6 copies `xs` in and out. In place, Rust stops with "already mutably borrowed", and Swift stops with an access conflict (rustc 1.100.1, Swift 6.4.2).

## TYP7 — Generics and capabilities [0.1] and [next]

`fn first<T>(xs: T[]): T?`, `type Box<T> = { value: T }`. A constraint is written `<T extends Comparable>`. Several capabilities are joined with `&`: `assertEqual` has the constraint `<T extends Equatable & Display>` (MOD4). A type meets a joined constraint when it has each capability. In a type, `&` stands only in a constraint: the intersection type `A & B` is not in Canoa (SYN15).

**Capabilities.** Five built-in capabilities: `Equatable`, `Hashable`, `Comparable`, `Display`, `Json`. They are derived by the table below and by nothing else. `Hashable` implies `Equatable`. `Comparable` implies `Equatable`.

**Operators.** `==` and `!=` exist exactly for `Equatable` types, `<` `<=` `>` `>=` exactly for `Comparable` types. A record with a function field has no `==`, no order and no text: the error names the field. An optional is not `Comparable`: `age < 18` with `age: int?` is an error that says "test for `null` first".

User-defined `interface` with `impl Interface for Type` and dynamic dispatch: **[next]**.

**The capability table of TYP7.** The conformance suite has one case for each cell.

| Type | `Equatable` | `Hashable` | `Comparable` | `Display` | `Json` |
| --- | --- | --- | --- | --- | --- |
| `bool` | yes | yes | yes (`false` first) | yes | yes |
| `int`, fixed-width whole numbers | yes | yes | yes | yes | yes |
| `float`, `f32` | yes (VAL10) | no | yes (VAL10) | yes | yes |
| `char` | yes | yes | yes (scalar value) | yes | yes |
| `string` | yes (STR5) | yes | yes (STR5) | yes | yes |
| `Bytes` | yes | no | no | no | yes (Base64) |
| enum without payload | yes | yes | yes (declaration order) | yes | yes |
| enum with payload | if all payloads | no | if all payloads (variant order, then the payload fields in order) | if all payloads | if all payloads |
| record, tuple | if all parts | no | if all parts (parts in order) | if all parts | if all parts |
| `T?` | if `T` | no | no | if `T` | if `T` |
| `T[]` | if `T` | no | if `T` (element by element, then the shorter first) | if `T` | if `T` |
| `Set<T>`, `Map<K, V>` | yes, if `V` (same entries, order ignored) | no | no | if the parts | if the parts |
| `Error` (ERR5) | yes | no | no | yes | yes |
| `Headers` (STD4) | yes | no | no | yes | yes (an object) |
| `TextWriter` (STR4), a range | no | no | no | no | no |
| function, `Task`, foreign type | no | no | no | no | no |

A record or an enum that has no finite value is not `Json` (STD3).

**Shared native types.** On Rust, `i64` has the native type of `int`, and `Bytes` has the native type of `u8[]` (NUM1, NUM3, STR6). On Swift, `Bytes` has the native type of `u8[]`. The runtime trait (Rust) or protocol (Swift) of the `Json` bound (TYP13) has one codec for each native type: for these native types, the codec of `int` or of `u8[]`. So `i64` and `Bytes` stay `Json`, but in a build unit that has the Rust target, neither of them can be a type argument for a type parameter whose constraint holds `Json`. In a build unit that has the Swift target, `Bytes` cannot be such a type argument either. Such a type also cannot stand inside that type argument, at any depth: as an element of an array or a `Set`, a key or a value of a `Map`, a part of a tuple, the type inside an optional, a field of an inline record type or a type argument of a named type (R5-011). For example, in a build unit that has the Rust target, `json.encode(n)` with `n: i64`, `json.encode(ids)` with `ids: i64[]`, `json.encode(p)` with `p: { id: i64 }` and `json.encode(b)` with `b: Box<i64>` are the error `json-type-argument` (`../language/types-and-checking.md`, section 10.3). The message names the remedy, and the error has no automatic fix: put each such value in a record field. With `type Id = { value: i64 }`, `ids` becomes an `Id[]` (R5-011). A field of a named record and a payload field are not type arguments. Their declared types may hold `i64` or `Bytes` at any depth. With `type Box<T> = { value: T }`, the fields `n: i64`, `ids: i64[]`, `p: { id: i64 }` and `b: Box<i64>` are legal in a `Json` record on every target. The codec of the record or enum calls the codec of the declared type of each field. For `i64` and `Bytes` it is the codec of that Canoa type (`../toolchain/ir.md`, section 8.3.4). Some types hold one of them at a generic place, on a target that shares its native type. For such a type it is a codec that the compiler generates for exactly that type, with its type arguments put in. It is not the generic impl of the trait or the generic conformance to the protocol (`../toolchain/ir.md`, section 8.4, rule 5). A type argument that a declared type writes is still a type argument. With `type Envelope<T extends Json> = { data: T }`, the field `e: Envelope<i64>` is the error `json-type-argument`, because the functions of `impl Envelope<T>` reach `T` through the bound (R5-011).

**Why.** Capabilities come from the table and from nothing else, and the table had no row for `Error`, `Headers`, `TextWriter` or a range. `assertEqual` on a `Result<T, Error>` needs `Error` to be `Equatable` and `Display`. MOD4 gives `assertEqual` two capabilities on one type parameter, and a constraint had no form for two. Shared native types: rustc 1.100.1 rejects a second impl of the codec trait for `i64` and for `Vec<u8>` (E0119), and swiftc 6.4.2 rejects a second conformance of `Array` to the codec protocol, also with other conditional bounds. So the `Json` bound gives an `i64` the codec of `int` on Rust: `json.encode(ids)` with `ids: i64[]` would give `[1]` there and `["1"]` on TypeScript (STD3). A field names its Canoa type, so the codec of its record calls the codec of exactly that type and needs no bound. A type argument for a type parameter whose constraint holds `Json` reaches generic code, whose codec comes from the bound. That code is the body of a generic function, or a function of the `impl` of a generic type (R5-011).

## TYP8 — Inference

Inference is local, in two directions: an expected type flows into literals, lambdas and `.Variant` forms; types flow out of expressions.

**Functions.** A `fn` declaration writes its parameter types and its result type (no result type means `void`; a `fn` that returns a value and writes no result type is an error, and the fix inserts the type). A lambda infers both.

**Top-level bindings.** A top-level `const` or `let` that is exported or public writes its type, or has a number, string, `bool` or `char` literal as its initializer. A private top-level `const` or `let` is inferred inside its file, in the order of its dependencies; a cycle is an error.

So the summary of a module is syntax only: it can be read without checking a body, and an edit of a body never changes it. For an exported or public binding, the summary also records whether its initializer has the form of TYP9, point 4, which runs no code. That is syntax too.

**Implicit conversions.** Where a value of one type is found and another type is expected, the value converts only by these conversions:

- `int` to `float` (NUM2);
- `T` to `T?`, and the literal `null` to any optional type (TYP4, TYP5);
- a function value with `n` parameters to a function type with more parameters whose first `n` parameter types, result type and `async` mark are the same; the extra arguments are dropped (TYP6);
- a generic function to a function type, by instantiation (TYP13);
- a foreign value to the Canoa type that is written at its position (FFI5a, point 3);
- an error value that is `Display` to `Error`, where `try` returns it from a function or lambda that fails with `Error` (ERR1);
- a value to an enum, by the variant with the mark `from` that takes the kind of the value (SYN5; `../language/types-and-checking.md`, section 5.4).

`T` to `T?` can follow the conversion of NUM2, TYP6 or TYP13: an `int` fits a `float?`. A generic function with fewer parameters is instantiated first and then takes the conversion of TYP6. No other two conversions chain, and there is no other implicit conversion. A number literal takes its type from the expected type (NUM4), and an expression of type `never` fits every type; neither is a conversion. The conversion to an enum applies the others to the payload of the variant, and only `T` to `T?` can follow it. A value never becomes a raw-value enum, or a variant without the mark `from`, by itself (SYN5). It never becomes a named record, or an inline record with its fields in another order (TYP2). No conversion applies inside a type: `int[]` does not fit `float[]` or `int?[]`, and `(x: int) => int` does not fit `(x: int) => float`.

**Why.** The words "a literal" let a record or array literal with a call inside set the type of an export. Then the summary was not syntax only (MOD6). The conversions were spread over six decisions (NUM2, TYP5, TYP6, TYP13, FFI5a, ERR1), and no decision said that the list is closed. NS 42 of the POC made a value a variant when its type was the payload of exactly one variant; Canoa does it only for a variant with the mark `from`, by the kind of the value and not by the type that fits, and no two marked variants take one kind: so the declaration shows the conversion, and a new mark never changes in silence a call that compiled (CD-types-87).

## TYP9 — Narrowing

A fact is attached to a path: a root followed by zero or more record or payload fields (`a`, `a.b.c`). The root is a local binding, a parameter (also `self`), a top-level `let` or a top-level `const`. An index or a call is never part of a path.

(1) **Start.** A fact starts at a test: `p != null`, `p == null`, `p is .V`, their combinations with `!`, `&&` and `||`, a `match` arm, an early exit (`if (p == null) { return }`, `p ?? return`). A fact that `p` is not `null` also starts at an assignment to a path `p` of type `T?` of a value whose type is not optional, and at a declaration `let p: T? = e` or `const p: T? = e` where the type of `e` is not optional. A foreign value (FFI5a) starts no fact: it has no Canoa type, and at a `T?` position it can be `null`.

(2) **Flow.** A fact holds at a point when it holds on every path that reaches the point. At the end of an `if` it holds when it holds at the end of each branch that does not end with `return`, `break`, `continue` or a trap. At the end of a `match` it holds when it holds at the end of each arm that does not end in one of these ways. The end of a `match` is reached only from the ends of its arms (SYN6). A point that no path reaches is the exception: no fact holds there. Each path there has its declared type, and such a point changes no fact at another point. A statement that no path reaches gets no diagnostic of step 3 (TOOL2) other than the error of unreachable code (TOOL5). The head of a loop is reached also from the end of its body.

(3) **End by a write.** A fact about `a.b.c` ends at an assignment to `a`, `a.b` or `a.b.c` (also `op=`, `++`, `--`), and when one of them is passed with `&`, is the receiver of a `&self` method, or is the collection of `for (&x of ...)`. A lambda whose body, or a lambda inside it, holds one of these writes on the path or on a prefix of it ends the fact at the place where the lambda is written; cases in `tests/check/` (TEST2) cover this clause for an assignment and for a `&self` call. A write to a field below the path keeps the fact (TYP3).

(4) **End by others.** If the root is a shared variable (VAL1), the fact also ends at every call, at every `await`, at every operation on a foreign value that can run TypeScript code (FFI5a, point 11), at a record literal that leaves out a field with a default, and at a use of another top-level binding, unless the initializer of that binding is built only from literals (number, string, `char` and `bool` literals, a template with no hole, `null`), operators, array and tuple literals, and variants written with a leading dot (SYN5). Such an initializer runs no code. Each of the other points may run code (hidden calls, VAL8). A use of the root itself does not end its fact: the use that started the fact already ran the initializer of the root. No fact of MOD7 is used: the form of an initializer is syntax, and the summary records it for an exported or public binding (TYP8). The error names the call and the idiom: "`current` can change in the call to `log`. Take a `const` first: `const user = current ?? return`". At a hidden call, the error names the binding or the default whose code runs there.

The class of a lambda that TYP9 uses is syntax: a lambda is direct only when it is written as an argument of a prelude function whose parameter the prelude text declares "only called" (VAL7). Every other lambda is a lambda value, and "shared variable" uses this class. The inferred fact "only called" (MOD7) chooses the representation and nothing else.

(5) **Lambdas.** A root can change when it is a `let`, an `&` parameter, `&self` or the variable of `for (&x of ...)`. Every other root is read-only: a `const`, a parameter without `&`, `self`, a loop variable without `&`, a name that a `match` pattern binds. A lambda body starts with the facts that hold where the lambda is written, except the facts about a path whose root can change. A fact about a path whose root is read-only holds inside lambdas and ends only with its scope. Inside the body, points 1 to 4 apply as in any body: a test there starts a fact also on a path whose root can change.

(6) No type rule reads the body of another function (NS 86 is dropped; G11). One case in `tests/check/` proves it: a callee that starts to store its callback creates no error in a caller.

**Why.** NS 86 is a decision of the POC (`canoa-specs/survey/poc-spec-decisions.md`). The class of a lambda: "shared variable" is defined by "lambda value" (VAL1), and a direct lambda was defined by the inferred fact "only called". So an edit inside a callee (it now stores its callback) ended a fact in the caller and created an error there, against G11 and point 6. The test mode `--facts=conservative` made every lambda a lambda value, so cases that compile got errors. The lambda clause of point 3: in `let cur: Node? = first; if (cur != null) { xs.forEach((v) => { cur = null }); print(cur.name) }` the lambda is direct, so `cur` is not a shared variable, and point 4 does not apply. Without the clause the fact survived, and `cur.name` read `null`: a native exception in TypeScript and a crash in Swift, with no Canoa trap line. The same held for an `&` parameter that a direct lambda writes. The lambda clause counts every write of point 3. With assignments and `&` alone, `if (state is .Running) { xs.forEach((v) => { state.stop() }); print(state.pid) }`, where `stop` is a `&self` method that sets `.Idle`, kept the fact, and `state.pid` read a variant that was gone. A top-level `const` never changes, so it is a root as a local `const` is; point 5 already spoke of a `const` root. An assignment starts a fact on every path that can be assigned, as in TypeScript: after `user.address = addr`, `user.address.city` needs no test. A foreign value has no Canoa type, and at a `T?` position it can be `null` (FFI5a, point 3), so `let title: string? = input.value` starts no fact. Point 4 names the operations on a foreign value because a getter or a setter can call a Canoa lambda that sets the variable to `null` (FFI5a, point 11). Point 5 named only a `let`, a `const` and a parameter without `&`. A read-only root never changes, so its facts hold also in a lambda value that runs later; a root that can change follows the rule of a `let`. The old words "does not hold inside a lambda body" also read as "a test inside the body gives no fact". `tsc` narrows there, and points 3 and 4 end such a fact inside the body. A point that no path reaches: by the words "on every path", every fact would hold there. After a `return`, a `p: T?` would have the type `T`, and a `match` would need no arm. The printers of TypeScript and Kotlin keep code after a call of a `never` function. tsc 7.0.2 and kotlinc 2.4.10 type such code with the declared types: both reject `foo(trap("x"), p.name)` for `p: User?`, so the checker reports it too (measured). A whole statement that no path reaches is already an error, and no target sees it, so it reports nothing else.

## TYP10 — No general union type [0.1] and [later]

No general union type `A | B` in **[0.1]**. `T?`, enums and raw-value enums cover the uses; a TypeScript string-literal union is a raw-value enum (and it is emitted to TypeScript as a string-literal union).

`type X = A | B` is an error that shows the `enum` form, and the fix writes the enum.

Untagged unions of types: **[later]**.

## TYP11 — Type aliases

`type Name = OtherType` is an alias (a second name, not a new type). A cycle of type aliases is an error.

## TYP12 — Foreign types [0.1] and [later]

A foreign type is opaque: `extern type` gives it a Canoa name and a native type for each target.

A value of a foreign type is a handle with identity: a second binding names the same native object. Canoa never copies it and derives no capability for it.

A value of a foreign type is not a foreign value of FFI5a: the operations of FFI5a (member access, calls, `new`, `as`) are only for values of `ts:` imports. A value of a foreign type is used through `extern fn`s.

The native type must fit that rule:

- TypeScript and Kotlin: any object type.
- Swift: a class, an actor or an immutable value.
- Rust: a type that is `Clone` with handle meaning (`Rc<T>`, `Arc<T>`, a `Copy` id), and the emitter writes `.clone()` for a second holder.

**Cycles.** Canoa has no weak reference in 0.1. A reference cycle can pass through native objects: two native objects that hold each other, or a native object that keeps a Canoa function value that captures the object (a lambda that an `extern fn` stores, such as a Swift delegate). The no-cycle rule of VAL7 does not cover such a cycle. Rust and Swift count references and never free it; TypeScript and Kotlin free it. Only the memory use differs (G10, point 1). Host code breaks the cycle with native means: an `extern fn` that drops the stored function value, or a weak reference inside host code. A weak reference to a value of an `extern type` is **[later]**: it needs a use case that host code cannot serve.

**Why.** Limit 2 of the POC: no decision covered a cycle through foreign objects, and VAL7 covers only captured `let`s. A collector frees the cycle on TypeScript and Kotlin; on Rust and Swift the host code that made the native objects can break it.

## TYP13 — Generic code on four targets

A type parameter with a constraint, and every type parameter whose values the body copies, compares, prints or encodes, is compiled with the native mechanism where the target has one: a trait bound in Rust (`T: Clone`, `PartialEq`, ...), nothing or a protocol of the runtime in Swift. In Swift a tuple is the runtime struct `CnTuple2<A, B>` (TGT4).

**Hidden parameters.** In TypeScript and Kotlin the function gets one hidden parameter for each derived function that it needs (copy, equality, compare, text, codec), and the caller passes the generated function of the type argument (`cn_copy_Member`, `::cn_copy_Member`). The text has two functions: the text at the top level and the text inside another value (STR7). They differ for a `string`, a `char`, a raw-value enum with `string` raw values and an optional of one of them. So the constraint `Display` names both, the top level first, and the caller passes both. In Rust and Swift the trait and the protocol of `Display` have both functions as methods. Kotlin has one more hidden function, the list factory: generic code builds its lists with the list factory of the type argument (TGT5). The list factory belongs to the primitive lists, which are a speed form: the plain form `MutableList<T>` lands first (ROAD, rule 4).

**Which functions.** Constraint functions follow the declared constraints. A `public` generic function, an `extern fn` and a generic function used as a value always take the copy function of every type parameter (`T: Clone` in Rust). For every other function the copy function is a fact (MOD7): the facts say which type parameters need it.

- A generic function used as a value: a function value has no hidden parameter, and its type has no type parameter, so the type arguments are known at the use. The use writes an adapter, and the adapter is the function value. The adapter takes the copy function of every type argument with it and passes to the generic function the hidden functions that its facts ask for (as for the owned parameter of VAL5). So the generic function itself follows its facts, and the declaring module does not depend on its users (MOD6).
- In Kotlin every generic function takes the list factory of every type parameter. So the list factory is no fact, and a `public` signature does not follow the body.

No run-time type test and no mark on a value. `interface` will use the same scheme.

**Why.** `fn pair<T>(x: T): T[] { return [x, x] }` put one object twice in the result on TypeScript; a run-time `cn_copy` by type test was 4.1 to 7.1 times slower than a passed function (`canoa-specs/survey/critique-performance.md`, E16) and cannot tell a record from a foreign object. The copy function of a `public` function: a hidden parameter that followed the body changed the native signature, so `public fn pair<T>(x: T): T[]` lost a parameter when its body stopped copying. Rust had the same drift with `T: Clone`. MOD2 says that no body can change a `public` signature (C-2). The facts, not the summary: a summary is syntax only (MOD6), and what a body copies is not syntax. No hash: only simple types are keys in 0.1, and a derived hash comes with record keys, which are [next] (TYP5). The old text named a body that "hashes" but had no hash parameter. The tuple: a Swift tuple cannot conform to a protocol, so a tuple as a constrained type argument, or `==` on an array of tuples, did not compile. The list factory: generic code is erased in Kotlin, so `fn one<T>(x: T): T[]` built an `ArrayList`, and `const xs: int[] = one(1)` then held an `ArrayList<Long>` where a `CnLongList` is expected. One text function served both levels of STR7, so a generic text function wrote a `string` part with no quotes on TypeScript and Kotlin: `print(Box<string> { value: "a" })` gave `{ value: a }` (ruling R5-015).
