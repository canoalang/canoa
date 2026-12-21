# TypeScript differences

Canoa reads like TypeScript, and most TypeScript forms mean the same thing in it.
This page lists the false friends: forms that mean something else in Canoa, and
TypeScript forms that Canoa does not have, each with the Canoa form that does the work.

The compiler knows each form below. Its message names the Canoa form, and `canoa fix`
applies the fixes that are marked safe. The full table, with every message and fix, is
[the table of SYN14](../../spec/language/typescript-forms.md) in the specification.

## Contents

- [The same text, another meaning](#the-same-text-another-meaning)
- [Declarations](#declarations)
- [Types](#types)
- [Statements](#statements)
- [Expressions and operators](#expressions-and-operators)
- [Classes and objects](#classes-and-objects)
- [Modules](#modules)
- [Async](#async)
- [Errors](#errors)
- [Numbers](#numbers)
- [Strings](#strings)
- [Arrays and collections](#arrays-and-collections)
- [JSON, console and tooling habits](#json-console-and-tooling-habits)

## The same text, another meaning

These forms are legal Canoa and give no diagnostic, but they do not do what they do
in TypeScript.

| Form | TypeScript | Canoa |
| --- | --- | --- |
| `const b = a` for a record or an array | `b` and `a` are one object | `b` holds its own copy |
| `f(a)` where `f` changes its parameter | the caller sees the change | the parameter is read-only; a change needs `&a` |
| `a == b` on records, arrays, enums | compares identity | compares content |
| `xs[i]` out of range | `undefined` | a trap |
| `x!` on `null` | no check | a trap |
| `[1, "a"]` | an array of `number \| string` | a tuple `[int, string]` |
| `${e}` of an enum without raw values | the number of the member | the name of the variant |
| `int` arithmetic | 64-bit floating point | 53-bit whole numbers that trap on overflow |
| `xs.sort()` | by the text of each element | by value |
| `s.at(i)` and the positions of `string` functions | UTF-16 units | Unicode scalars |
| `xs.includes(x)`, `xs.indexOf(x)` on records | by identity | by content; `indexOf` gives `int?` |
| `xs.push(x)`, `m.set(k, v)`, `s.add(v)` | give the length, the map, the set | give `void` |
| a top-level `let` or `const` | runs when the module loads | runs at its first use |
| `Math.floor(x)`, `Math.round(x)` | a number | an `int`; out of range traps |

<!-- test: run -->
```canoa
type Point = { x: int, y: int }

enum Color { Red, Green }

export fn main() {
  const a: Point = { x: 1, y: 2 }
  let b = a
  b.x = 5
  print(a.x)
  const c: Point = { x: 5, y: 2 }
  print(b == c)
  let xs = [10, 9, 1]
  xs.sort()
  print(xs)
  print(`${Color.Green}`)
  print("é".count())
}
```

```text
1
true
[1, 9, 10]
Green
1
```

## Declarations

[Specification](../../spec/language/typescript-forms.md#3-declarations).

| TypeScript | Canoa |
| --- | --- |
| `function add(a, b) { ... }` | `fn add(a: int, b: int): int { ... }`: every parameter and the result have a type |
| `var x = 1` | `let x = 1`, or `const x = 1` when it never changes |
| `let a = 1, b = 2` | one name for each `const` or `let` |
| `let total: number` with no value | `let total: int = 0` |
| `export const f = (x) => ...` | `export fn f(x: int): int { ... }` |
| `text = text.trim()` on a parameter | `fn clean(&text: string)`, or a copy: `let t = text` |
| `const { size = 10 } = options` | a default on the record field, `size: int = 10`, or `?? 10` |
| `const [first, ...rest] = xs` | `xs[0]` and `xs.slice(1)` |
| `[a, b] = [b, a]` | `xs.swap(i, j)`, or a third variable |
| overloads | one `fn` with an options record, or two names |

<!-- test: error CN1502 -->
```canoa
export function add(a: int, b: int): int {
  return a + b
}
```

`canoa fix` writes `fn` in place of `function`: the fix is safe.

## Types

[Specification](../../spec/language/typescript-forms.md#4-types).

| TypeScript | Canoa |
| --- | --- |
| `interface User { ... }` | `type User = { ... }`; a record type is nominal and has no `extends` |
| `type Mode = "light" \| "dark"` | `enum Mode: string { Light = "light", Dark = "dark" }` |
| `type Shape = Circle \| Rect` | `enum Shape { Circle(radius: float), Rect(width: float, height: float) }` |
| `T \| null`, `T \| undefined` | `T?` |
| `A & B` | one record type with the fields of both; `&` joins capabilities only in a constraint |
| `number` | `int` for whole numbers, `float` for numbers with a fraction |
| `boolean` | `bool` |
| `any`, `unknown`, `object` | the type itself; `json.Value` for JSON of unknown shape |
| `bigint` | `i64` |
| `Array<T>` | `T[]` |
| `Readonly<T>` and the other read-only types | `T`: a `const` binding is read-only as a whole |
| `Record<K, V>`, `{ [key: K]: V }` | `Map<K, V>` |
| `keyof`, `typeof` in a type, `Partial<T>`, `Pick<T, K>` and other type functions | a declared type |
| `<T = int>` | `<T>`; a type parameter has no default |

<!-- test: error CN2119 -->
```canoa
type Mode = "light" | "dark"
```

## Statements

[Specification](../../spec/language/typescript-forms.md#5-statements).

| TypeScript | Canoa |
| --- | --- |
| `if (c) f()` | `if (c) { f() }`: a body is a block |
| `for (let i = 0; i < n; i++)` | `for (const i of 0..<n)` |
| `for (let x of xs)` | `for (const x of xs)`, or `for (&x of xs)` to change the elements |
| `for (const k in o)` | `for (const k of m.keys())`, or `for (const i of 0..<xs.length)` |
| `do { ... } while (c)` | `while (true) { ... if (!c) { break } }` |
| `switch (x) { case a: ... }` | `match (x) { a => { ... } }`; an arm never falls through |
| `++x`, `y = x++` | `x++` as a statement of its own |
| `a = b = 0`, `if (x = f())` | one assignment for each statement |
| `save(todo)` that returns a `Result` | `try save(todo)`, a `match`, or `_ = save(todo)` |

<!-- test: error CN1519 -->
```canoa
export fn sum(xs: int[]): int {
  let total = 0
  for (let i = 0; i < xs.length; i++) {
    total += xs[i]
  }
  return total
}
```

## Expressions and operators

[Specification](../../spec/language/typescript-forms.md#6-expressions) and
[operators](../../spec/language/typescript-forms.md#7-operators).

| TypeScript | Canoa |
| --- | --- |
| `x => x + 1` | `(x) => x + 1` |
| `(t) => { ...t, done: true }` | `(t) => ({ ...t, done: true })` |
| `undefined` | `null` |
| `if (name)`, `!name` on a value that is not a `bool` | `if (name != null)`, `if (!text.isEmpty)`, `if (n != 0)` |
| `a \|\| b` for a default | `a ?? b` |
| `a && a.b` | `a?.b` |
| `x as T` on a Canoa value | a call: `int(x)`, `float(x)`, `string(x)`, `Math.round(x)` |
| `typeof x`, `x instanceof T` | `x is .Variant`, or `match` |
| `xs.map(s.trim)` | `xs.map((s) => s.trim())` |
| `shape.kind == "circle"` | `shape is .Circle` |
| `===`, `!==` | `==`, `!=`; they compare content |
| `"n = " + n` | `` `n = ${n}` `` or `"n = " + string(n)` |
| `k in o` | `m.has(k)`, `xs.includes(x)` |
| `x & 1`, `x >> 1` on an `int` | `i32(x) & 1`: bit operators take `i8` to `u64` |
| `x \| 0`, `~~x` | `Math.trunc(x)` |
| `-2 ** 2` | `-(2 ** 2)` or `(-2) ** 2` |
| `a < b < c` | `a < b && b < c` |

<!-- test: error CN1531 -->
```canoa
export fn same(a: int, b: int): bool {
  return a === b
}
```

## Classes and objects

[Specification](../../spec/language/typescript-forms.md#8-classes-and-objects).

| TypeScript | Canoa |
| --- | --- |
| `class Todo { ... }` | `type Todo = { ... }` and `impl Todo { fn m(self) { ... } }` |
| `this` | `self`, a declared parameter; `&self` to change it |
| `new Todo(...)` | a record literal `{ ... }`, or a static function `Todo.make(...)` |
| `readonly`, `private`, `protected`, `static`, `abstract` | none: no `export` is private, and a function without `self` is static |
| `const o = { ... }; o.n = 1` | `let o = ...` to change it |
| `for (const t of todos) { t.done = true }` | `for (&t of todos) { t.done = true }` |
| `delete o.k` | a `Map` and `m.delete(k)` |
| `Object.keys(o)`, `o[key]` on a record | the fields by name, or a `Map` |
| `Object.assign(a, b)` | `{ ...a, ...b }` |
| `structuredClone(x)`, `Object.freeze(o)` | `const b = a` |
| `Object.fromEntries(pairs)` | `Map(pairs)` |

<!-- test: error CN1506 -->
```canoa
export class Todo {
  title: string
}
```

## Modules

[Specification](../../spec/language/typescript-forms.md#9-modules).

| TypeScript | Canoa |
| --- | --- |
| `export default` | `export` by name |
| `import x from "./m"` | `import { x } from "./m"` |
| `import type { T } from "./m"` | `import { T } from "./m"` |
| `export * from "./m"` | `export { a, b } from "./m"` |
| `import { a } from "./todo.js"` | `import { a } from "./todo"` |
| `import { a } from "./models"` for a folder | `import { a } from "./models/user"` |
| `require("./m")` | `import` at the top of the file |

## Async

[Specification](../../spec/language/typescript-forms.md#10-async).

| TypeScript | Canoa |
| --- | --- |
| `Promise<T>` as a result type | `async fn f(): T`; a running call is a `Task<T>` |
| `load()` with no `await` | `await load()`, or `spawn load()` to run it with no wait |
| `load().then(f)` | `const r = await load()` |
| `Promise.all([a(), b()])` | `await Task.all([spawn a(), spawn b()])` |
| `new Promise(...)`, `Promise.race(...)` | none in 0.1 |
| `for await (const x of xs)` | `for (const t of tasks) { const x = await t }` |

## Errors

[Specification](../../spec/language/typescript-forms.md#11-errors).

| TypeScript | Canoa |
| --- | --- |
| `throw e` | `return .Err(Error("..."))`, or `trap("...")` for a bug |
| `try { ... } catch (e) { ... }` | `match (f()) { .Ok(x) => ..., .Err(e) => ... }` |
| `finally` | the code after the block; `defer` comes in a later release |
| `try f()` with another error type | `try f().mapErr((e) => ...)` |
| `e.stack`, `e.cause` | an `Error` has a `name` and a `message` only |

<!-- test: error CN1524 -->
```canoa
export fn load(): int {
  throw Error("not found")
}
```

## Numbers

[Specification](../../spec/language/typescript-forms.md#12-numbers).

| TypeScript | Canoa |
| --- | --- |
| `const half: number = n / 2` for a whole number | `n.div(2)` or `Math.floor(n / 2)` |
| `let total = 0; total += 1.5` | `let total = 0.0` |
| `parseInt(s)`, `parseFloat(s)`, `Number(s)` | `int.parse(s)`, `float.parse(s)`; they give `null` for bad text |
| `String(x)`, `x.toString()` | `string(x)` or `` `${x}` `` |
| `isNaN(x)`, `isFinite(x)` | `x.isNaN()`, `x.isFinite()` |
| `Number.MAX_SAFE_INTEGER` | `int.MAX` |
| `NaN`, `Infinity` | `float.NaN`, `float.Infinity` |
| `Math.pow(a, b)` | `a ** b` |
| `Math.max(...xs)` | `xs.max()`, which gives `null` for an empty array |
| `x.toPrecision(p)`, `x.toLocaleString()` | `x.toFixed(d)` only |
| `Math.random()` | none in 0.1 |

## Strings

[Specification](../../spec/language/typescript-forms.md#13-strings).

| TypeScript | Canoa |
| --- | --- |
| `'text'` | `"text"`; `'c'` is one `char` |
| `s.length` | `s.count()`, or `s.isEmpty` |
| `s[i]`, `s.charAt(i)` | `s.at(i)`, which gives `char?` |
| `s.charCodeAt(i)` | `s.at(i)?.code`; positions count scalars, not UTF-16 units |
| `s.substring(a, b)`, `s.substr(a, n)` | `s.slice(a, b)` |
| `s.replace(a, b)` | `s.replaceAll(a, b)`, or `s.splitOnce(a)` for the first match |
| `s.split("")` | `s.chars()` |
| `s.localeCompare(t)` | `compare(s, t)`; there is no locale |
| `s.toLocaleUpperCase()` | `s.toUpperCase()` |
| `/ab+c/`, `s.match(r)` | none in 0.1: `includes`, `split`, `replaceAll` |
| `String.fromCharCode(n)` | `string(char(n))` |

<!-- test: error CN2007 -->
```canoa
export fn size(name: string): int {
  return name.length
}
```

## Arrays and collections

[Specification](../../spec/language/typescript-forms.md#14-arrays-and-collections).

| TypeScript | Canoa |
| --- | --- |
| `xs.indexOf(x) == -1` | `xs.indexOf(x) == null`, or `!xs.includes(x)` |
| `new Array(n).fill(v)` | `Array.filled(n, v)` |
| `xs.fill(v)` | `for (&x of xs) { x = v }` |
| `xs.flat()` | `xs.flatMap((x) => x)` |
| `xs.length = 0` | `xs.clear()` |
| `xs.reduceRight(f, init)` | `xs.toReversed().reduce(f, init)` |
| `xs.with(i, v)`, `xs.toSpliced(...)` | a copy, `let ys = xs.slice()`, then a change of `ys` |
| `Array.from(x)` | `s.chars()`, `m.keys()`, `set.values()`, `Array.filled(n, v)` |
| `xs.sort((a, b) => a.price - b.price)` with a `float` key | `xs.sortBy((p) => p.price)` |
| `const xs = []` | `const xs: int[] = []` |
| `m[k]`, `m[k] = v` on a `Map` | `m.get(k)`, `m.set(k, v)` |
| `s.union(t)` and the other set operations | a loop |

<!-- test: error CN2704 -->
```canoa
export fn missing(xs: int[]): bool {
  return xs.indexOf(3) == -1
}
```

## JSON, console and tooling habits

[JSON and console](../../spec/language/typescript-forms.md#15-json-and-console) and
[tooling habits](../../spec/language/typescript-forms.md#16-tooling-habits).

| TypeScript | Canoa |
| --- | --- |
| `JSON.parse(s)` | `json.decode<T>(s)`, which checks the shape and gives a `Result` |
| `JSON.stringify(v)` | `json.encode(v)`; there is no indentation and no replacer |
| `console.log(a, b)` | `` print(`${a} ${b}`) ``: `print` takes one value |
| `console.assert(c, m)` | `assert(c, m)` |
| a statement at the top level | `export fn main() { ... }` |
| `test("name", () => { ... })`, `describe`, `it` | `test "name" { ... }` |
| `expect(a).toBe(b)` | `assertEqual(a, b)` |
| `process.env.X`, `process.argv` | `env.get("X")` of `std:env`, `process.args()` of `std:process` |
| `setTimeout(f, ms)` | `await time.sleep(ms)` of `std:time`, and `spawn` |
| `fetch(url)` | `await http.fetch({ url })` of `std:http`, on the TypeScript target only |
| `Date.now()` | `time.now()` of `std:time`; there are no dates |
| `document`, `window` | `import { document } from "ts:global"` on the TypeScript target |

The same work in Canoa:

<!-- test: run -->
```canoa
import * as json from "std:json"

type Todo = { id: int, title: string, done: bool = false }

export fn main() {
  const todo: Todo = { id: 1, title: "write" }
  print(json.encode(todo))
  match (json.decode<Todo>(`{"id": 2, "title": "ship"}`)) {
    .Ok(next) => print(`${next.id} ${next.title}`),
    .Err(error) => print(error.message),
  }
  match (json.decode<Todo>(`{"id": "x"}`)) {
    .Ok(next) => print(next.title),
    .Err(error) => print(error.message),
  }
}
```

```text
{"id":1,"title":"write","done":false}
2 ship
expected a number, found a string
```
