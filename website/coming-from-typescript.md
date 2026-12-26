# Coming from TypeScript

Canoa reads like TypeScript. This page lists what is the same, what reads the same and means something else, and each TypeScript form that Canoa does not have, with the Canoa form. `canoa fix` applies the fixes marked safe.

## Names

A Canoa name holds the ASCII letters, the digits and `_`, and does not start with a digit. `$` and letters outside ASCII are not part of a name. A foreign name that holds `$`, such as `$` of a TypeScript library, is used only in raw text, for example in the body of an `extern fn`: ``extern fn appText(): string { ts`$("#app").text()` }``.

## The same in Canoa

| TypeScript | Canoa |
| --- | --- |
| `const x = 1`, `let x = 1`, with or without a type | the same; one name for each `const` or `let` |
| `// line` and `/* block */` comments | the same |
| a line end or `;` at the end of a statement | the same |
| `fn` declarations with typed parameters and a result type; default values; a rest parameter `...xs: T[]` | the same |
| optional parameters and fields `x?: T` | the same; the type is `T?` |
| arrow lambdas `(x) => x + 1`, `(x: int) => { ... }`, `async (x) => ...` | the same |
| template strings `` `a ${b}` `` | the same |
| `"text"` with the escapes of TypeScript | the same |
| `x?.y`, `x ?? y`, `x ??= y`, `x!` | the same; `x!` traps on `null` |
| `c ? a : b` | the same |
| `+=`, `-=`, `*=`, `/=`, `%=`, `<<=`, `>>=`, `&=`, `\|=`, `^=`, `??=` | the same |
| `x++` and `x--` as statements | the same |
| `if (...) { } else if (...) { } else { }`, `while (...) { }` | the same |
| `for (const x of xs) { }` over an array, and `for (const c of s)` over a string | the same; a string gives its scalars |
| `break`, `continue`, labels on loops `outer: for (...)` | the same |
| `return`, `return x` | the same |
| `const { a, b } = r`, `const [x, y] = pair` | the same; a pattern reads a record or a tuple |
| spread `[...xs, y]`, `{ ...r, done: true }`, `f(...xs)` for a rest parameter | the same |
| record literals `{ title, done: false }` with a named type | the same |
| `type Name = { a: T, b?: U }` | the same; the type is nominal |
| `type Alias = OtherType` | the same |
| `T[]`, `[A, B]` tuple types, `(x: int) => int` function types | the same |
| `pair[0]`, `pair[1]` on a tuple with a literal index | the same |
| `xs[i]` on an array | the same; out of range traps |
| generic functions and types `fn f<T>(x: T): T`, `type Box<T> = { value: T }`, calls `f<int>(x)` | the same |
| `<T extends A & B>` | the same; `&` joins capabilities only in a constraint |
| `enum Color { Red, Green }`; `enum Mode: string { Light = "light" }` | the same; a variant is written `.Red` where the type is known |
| `async fn f(): T`, `await f()` in an `async fn`, an `async` lambda or a `test` block | the same; the result type is the awaited type |
| `import { a, b as c } from "./m"`, `import * as m from "./m"` | the same |
| `export` before a declaration; `export { a } from "./m"` | the same |
| `void` as a result type; `never` | the same |
| `null` | the same; the one absent value |
| `==` and `!=` | the same spelling; see section 18 for the meaning |
| `+`, `-`, `*`, `%`, `**`, `<`, `<=`, `>`, `>=`, `&&`, `\|\|`, `!` | the same on numbers and `bool` |
| number literals `1_000`, `0xff`, `0b1010`, `1.5e3` | the same |
| the names that `prelude-and-std.md`, section 15, marks "same" or "listed difference" (`xs.map`, `xs.filter`, `s.trim()`, `m.get(k)`, `Math.floor`, ...) | the same name; a listed difference is printed in section 18 |
| `new X(...)`, `x as T`, member access and calls on a foreign value from a `ts:` import | the same; Canoa checks none of it |

## The same text, another meaning

| Form | TypeScript | Canoa |
| --- | --- | --- |
| `const b = a` for a record or an array | `b` and `a` are one object | `b` has its own value, a copy of `a` |
| `f(a)` where `f` changes its parameter | the caller sees the change | the parameter is read-only; a change needs `&a` |
| `a == b` on records, arrays, enums | compares identity | compares content |
| `xs[i]` out of range | `undefined` | a trap |
| `x!` on `null` | no check | a trap |
| `[1, "a"]` | an array of `number \| string` | a tuple `[int, string]` |
| `${e}` of an enum without raw values | the number of the member (`0`, `1`) | the name of the variant (`Red`) |
| `int` arithmetic | 64-bit floating point | 53-bit whole numbers that trap on overflow |
| `xs.sort()` | by the text of each element | by value, with `compare` |
| `s.at(i)` and the positions of `string` functions | UTF-16 units | scalars |
| `xs.includes(x)`, `xs.indexOf(x)` on records | by identity | by content; `indexOf` gives `int?` |
| `xs.push(x)`, `m.set(k, v)`, `s.add(v)` | give the length, the map, the set | give `void` |
| a top-level `let` or `const` | runs when the module loads | runs at its first use |
| `Math.floor(x)`, `Math.round(x)` | a number | an `int`; out of range traps |
| `json.encode` of a `Map` and of an `i64` | (no such type) | an object or pairs; a string |

## Declarations

### `ts-function`

- `function name(...) { ... }` as an item or a statement, also after `export` and `async`: "Canoa declares a function with `fn`: `fn <name>(...) { ... }`." Fix: replace `function` with `fn`. Safe: yes.

TypeScript: `function add(a: int, b: int): int { return a + b }`

Canoa: `fn add(a: int, b: int): int { return a + b }`

### `ts-function-value`

- `function (...) { ... }` or `function name(...) { ... }` where an operand starts, also after `async`: "A function value is a lambda: `(<params>) => { ... }`." Fix: when the form has no type parameters: delete the text from `function` to the `(` of the parameters (the word, the name and the white space), and replace the text between the `)` of the parameters and the `{` of the block (white space, and `:` with the result type) with ` => `. Safe: yes when the form has no result type and its name, if any, is not used in its body.

TypeScript: `xs.forEach(function (x) { print(x) })`

Canoa: `xs.forEach((x) => { print(x) })`

### `ts-var`

- `var x = ...`: "Canoa declares a variable with `let`, or with `const` when it never changes: `let <name> = ...`." Fix: replace `var` with `let`. Safe: yes.

TypeScript: `var count = 0`

Canoa: `let count = 0`

### `ts-multi-binding`

- `let a = 1, b = 2`, `const a = 1, b = 2` (SYN3): "One `const` or `let` declares one name: write `<word> <name> = ...` on a line of its own." Fix: replace each `,` between two bindings, with the white space after it, by a line end, the indentation of the declaration, and the attributes, the visibility and the word of the first binding. Safe: yes.

```typescript
let low = 0, high = 10
```

```canoa
let low = 0
let high = 10
```

### `ts-let-empty`

- `let x: T` and `let x` with no value (SYN3): "`<name>` needs a value: `let <name>: <T> = ...`." With no written type: "`<name>` needs a value: `let <name> = ...`."

TypeScript: `let total: int`

Canoa: by hand: `let total: int = 0`

### `ts-param-type`

- `fn f(a, b)`: a parameter of a `fn` with no type: "A parameter of a `fn` writes its type: `<name>: T`."

TypeScript: `fn show(n) { print(n) }`

Canoa: by hand: `fn show(n: int) { print(n) }`

### `ts-no-result-type`

- a `fn` that returns a value and writes no result type (TYP8): "`<name>` returns a value. Write its result type: `fn <name>(...): <T>`." Fix: insert `: <T>` after the parameter list, `<T>` the type of the returned value. Safe: no.

TypeScript: `fn twice(n: int) { return n * 2 }`

Canoa: `fn twice(n: int): int { return n * 2 }`

### `ts-exported-lambda`

- `export const f = (x) => ...`, also with a written function type (SYN4): "An exported function is written with `fn`: `export fn <name>(...) { ... }`." Fix: replace the binding with `fn <name>(<params>)`; an expression body `e` becomes `{ return e }`; when the `const` writes a function type, write its result type after the parameters, and its parameter types on the parameters that write none. Safe: no.

TypeScript: `export const twice: (n: int) => int = (n) => n * 2`

Canoa: `export fn twice(n: int): int { return n * 2 }`

### `ts-param-assign`

- `text = text.trim()` where `text` is a parameter: "`<name>` is a parameter, and parameters are read-only. Write `&<name>` to change the caller's value, or copy it: `let t = <name>`." Fix: insert `&` before the parameter in the signature. Safe: no.

TypeScript: `fn clean(text: string): string { text = text.trim(); return text }`

Canoa: `fn clean(&text: string): string { text = text.trim(); return text }`

### `ts-pattern-default`

- `{ size = 10 }`, `[a = 0]` in a pattern (SYN1): "A pattern has no default; Canoa puts it on the field of the record type, `<field>: T = <value>`, or reads the field with `?? <value>`." Fix: delete the `=` and the value. Safe: no.

TypeScript: `const { size = 10 } = options`

Canoa: `const { size } = options`

### `ts-pattern-rest`

- `[first, ...rest]`, `{ a, ...others }` in a pattern (SYN1): "A pattern has no rest: read the fields by name, and for an array write `xs[0]` and `xs.slice(1)`."

TypeScript: `const [first, ...rest] = xs`

Canoa: by hand: `const first = xs[0]; const rest = xs.slice(1)`

### `ts-pattern-assign`

- `[a, b] = [b, a]`: a tuple literal on the left of `=` (SYN1): "The left side of `=` is one place: swap two elements with `xs.swap(i, j)`, or keep the old value in a `const`: `const old = <a>`."

TypeScript: `[a, b] = [b, a]`

Canoa: by hand: `const old = a; a = b; b = old`

### `ts-overload`

- two or more declarations of one function, all but one without a body (SYN15): "Canoa has no overloads: write one `fn` with an options record, or one `fn` for each form with a name of its own." Fix: when exactly one declaration has a body: delete each declaration without a body, with the white space and the line end after it. Safe: no.

```typescript
fn label(n: int): string
fn label(n: int, unit: string): string
fn label(n: int, unit: string = ""): string { return `${n}${unit}` }
```

```canoa
fn label(n: int, unit: string = ""): string { return `${n}${unit}` }
```

## Types

### `ts-interface`

- `interface Name<T> extends ... { a: T; b: U }`: "A record type is written with `type`: `type <Name> = { ... }`." With an `extends` list, a note: "A record type has no `extends`: write the fields of `<base>` in it." Fix: when every member is a field and there is no `extends` list: replace `interface` with `type`; insert ` =` after the name, or after the type parameters when there are some; replace each `;` after a field that another field follows with `,`, and delete a `;` after the last field; insert `,` after the last token of a field that ends its line when another field follows; else none. Safe: yes.

TypeScript: `interface Point { x: float; y: float }`

Canoa: `type Point = { x: float, y: float }`

### `ts-union`

- `type X = A | B` with type members: "Canoa has no union type. Write an enum: `enum <Name> { ... }`." Fix: the enum of section 4.1. Safe: no.

TypeScript: `type Id = UserId | OrderId`

Canoa: `enum Id { UserId(value: UserId), OrderId(value: OrderId) }`

### `ts-literal-union`

- `type Mode = "light" | "dark"`, `type Bit = 0 | 1`: "A set of strings is an enum with raw values: `enum <Name>: string { ... }`." For `int` literals: "A set of numbers is an enum with raw values: `enum <Name>: int { ... }`." Fix: the raw-value enum of section 4.1. Safe: no.

TypeScript: `type Mode = "light" | "dark"`

Canoa: `enum Mode: string { Light = "light", Dark = "dark" }`

### `ts-nullable`

- `T | null`, `T | undefined`, `T | null | undefined` (TYP4): "Canoa has one absent value, `null`, and an optional type is written `T?`: `<T>?`." Fix: replace the union with `<T>?`, with parentheses by rule 1 of section 2.6. Safe: yes.

TypeScript: `let name: string | null = null`

Canoa: `let name: string? = null`

### `ts-intersection`

- `A & B` in a type outside a constraint (SYN15; ruling R1-042): "Canoa has no intersection type; `&` joins capabilities only in a constraint: `<T extends Equatable & Display>`." For two record types, a note: "Declare one record type with the fields of both." Fix: the record of section 4.2. Safe: no.

```typescript
type Named = { name: string }
type Aged = { age: int }
type Person = Named & Aged
```

```canoa
type Named = { name: string }
type Aged = { age: int }
type Person = { name: string, age: int }
```

### `ts-number`

- the type `number`: "Canoa has two number types, `int` for whole numbers and `float` for numbers with a fraction: write `int` or `float`." Fix: two fixes: `int`; `float`. Safe: no.

TypeScript: `const count: number = 0`

Canoa: `const count: int = 0`

### `ts-boolean`

- the type `boolean`: "The type of `true` and `false` is `bool`." Fix: `bool`. Safe: yes.

TypeScript: `let done: boolean = false`

Canoa: `let done: bool = false`

### `ts-any`

- the types `any`, `unknown`, `object`: "Canoa has no `<name>`: write the type, and for JSON of unknown shape write `json.Value`."

TypeScript: `let data: any = null`

Canoa: by hand: `let data: json.Value? = null`

### `ts-bigint`

- the type `bigint`: "Canoa has the 64-bit whole-number type `i64`, and `int` holds 53 bits: write `i64`." Fix: `i64`. Safe: no.

TypeScript: `let total: bigint = 0`

Canoa: `let total: i64 = 0`

### `ts-symbol`

- the type `symbol`, the value `Symbol(...)`: "Canoa has no symbols: a set of unique values is an enum, `enum <Name> { A, B }`."

TypeScript: `const id = Symbol("id")`

Canoa: by hand: `enum Tag { Id }`

### `ts-function-type`

- the type `Function`: "A function type writes its parameters and its result: `(x: int) => int`."

TypeScript: `let onDone: Function`

Canoa: by hand: `let onDone: () => void = () => {}`

### `ts-array-type`

- `Array<T>` in a type (`prelude-and-std.md`, section 2.2, point 5): "An array type is written `T[]`: `<T>[]`." Fix: write `<T>[]`, with parentheses by rule 1 of section 2.6. Safe: yes.

TypeScript: `let names: Array<string> = []`

Canoa: `let names: string[] = []`

### `ts-readonly-type`

- `Readonly<T>`, `ReadonlyArray<T>`, `ReadonlyMap<K, V>`, `ReadonlySet<T>`: "A `const` binding is read-only as a whole, so a type has no read-only form: write `<plain>`." Fix: write `<T>`, `<T>[]`, `Map<K, V>` or `Set<T>`, with parentheses by rule 1 of section 2.6. Safe: yes.

TypeScript: `fn sum(xs: ReadonlyArray<int>): int { return xs.length }`

Canoa: `fn sum(xs: int[]): int { return xs.length }`

### `ts-record-type`

- `Record<K, V>`; `{ [key: K]: V }` in a type: "A table with keys known at run time is a `Map`: `Map<<K>, <V>>`." Fix: write `Map<<K>, <V>>`. Safe: no.

TypeScript: `fn oldest(ages: Record<string, int>): int { return 0 }`

Canoa: `fn oldest(ages: Map<string, int>): int { return 0 }`

### `ts-type-template`

- in a type: `keyof T`, `typeof x`, `T["k"]`, `T[K]`, a template type: "Canoa has no computed types: write the type by its name, such as `string` or a declared `type`."

TypeScript: `type Field = keyof Todo`

Canoa: by hand: `enum Field { Title, Done }`

### `ts-utility-type`

- `Partial<T>`, `Required<T>`, `Pick<T, K>`, `Omit<T, K>`, `NonNullable<T>`, `ReturnType<F>`, `Parameters<F>`, `Awaited<T>`, `Exclude<T, U>`, `Extract<T, U>`, `InstanceType<C>`: "Canoa has no type functions: declare the record type that you need, such as `type TodoPatch = { title?: string, done?: bool }`."

TypeScript: `fn patch(todo: Todo, change: Partial<Todo>): Todo { return todo }`

Canoa: by hand: `type TodoPatch = { title?: string, done?: bool }` and `change: TodoPatch`

### `ts-type-param-default`

- `<T = int>` (SYN15): "A type parameter has no default: write `<T>`, and write the type argument where inference cannot find it." Fix: delete the `=` and the type. Safe: no.

TypeScript: `type Box<T = int> = { value: T }`

Canoa: `type Box<T> = { value: T }`

### `ts-enum-raw`

- `enum E { A = "a", B = "b" }` without a raw type (SYN5): "An enum with raw values names their type: `enum <Name>: string { ... }`." For `int` values: "An enum with raw values names their type: `enum <Name>: int { ... }`." Fix: insert `: string` or `: int` after the name. Safe: yes.

TypeScript: `enum Align { Left = "left", Right = "right" }`

Canoa: `enum Align: string { Left = "left", Right = "right" }`

## Statements

### `ts-no-parens`

- `if c { }`, `while c { }`, `for const x of xs { }`, `match x { }`: "The head of `<word>` takes parentheses: `<word> (<head>)`." Fix: insert `(` before the head and `)` after it. Safe: yes.

TypeScript: `if done { print("ok") }`

Canoa: `if (done) { print("ok") }`

### `ts-no-braces`

- `if (c) f()`, `else f()`, `while (c) f()`, `for (...) f()`: "The body of `<word>` is a block: `{ ... }`." Fix: insert `{ ` before the body statement and ` }` after it. Safe: yes.

TypeScript: `if (xs.length == 0) return 0`

Canoa: `if (xs.length == 0) { return 0 }`

### `ts-bare-block`

- `{ ... }` at the start of a statement: "A block stands after `if`, `else`, `while`, `for`, `=>` or a declaration. Remove the braces."

TypeScript: `{ const t = 1; print(t) }`

Canoa: by hand: `const t = 1; print(t)`

### `ts-for-c`

- `for (let i = 0; i < n; i++) { ... }`: "Canoa has no `for` with three parts. Loop over a range: `for (const i of 0..<n) { ... }`, or write a `while`." Fix: the range loop of section 5.1. Safe: no.

```typescript
for (let i = 0; i < names.length; i++) {
  print(names[i])
}
```

```canoa
for (const i of 0..<names.length) {
  print(names[i])
}
```

### `ts-for-let`

- `for (let x of xs)`, `for (var x of xs)`: "A loop variable is a copy of the element and cannot be `<word>`." Fix: two fixes: replace `<word>` with `const`; replace `<word>` with `&`, only when the pattern is a name. Safe: no.

TypeScript: `for (let t of todos) { print(t.title) }`

Canoa: `for (const t of todos) { print(t.title) }`

TypeScript (`var`): `for (var t of todos) { print(t.title) }`

Canoa: `for (const t of todos) { print(t.title) }`

### `ts-for-assign`

- `for (x of xs)`: "A `for` declares its own variable: `for (const <x> of ...)`." With a note: "In TypeScript this loop assigns a variable that is declared before it." Fix: insert `const ` before the pattern. Safe: no.

TypeScript: `for (t of todos) { print(t.title) }`

Canoa: `for (const t of todos) { print(t.title) }`

### `ts-for-in`

- `for (const k in o) { ... }`: "Canoa has no `for ... in`. Loop over the keys of a map, `for (const k of m.keys())`, or over the indexes of an array, `for (const i of 0..<xs.length)`."

TypeScript: `for (const k in ages) { print(k) }`

Canoa: by hand: `for (const k of ages.keys()) { print(k) }`

### `ts-do-while`

- `do { ... } while (c)`: "Canoa has no `do ... while`. Write `while (true) { ... if (!(<c>)) { break } }`." Fix: the loop of section 5.2. Safe: yes when the body holds no `continue` that targets this loop.

```typescript
do {
  line = next()
} while (line != "")
```

```canoa
while (true) {
  line = next()
  if (!(line != "")) { break }
}
```

### `ts-switch`

- `switch (x) { case a: ... }`: "Canoa has no `switch`. Write `match (<x>) { <pattern> => { ... } }`; an arm never falls through to the next." Fix: the `match` of section 5.3. Safe: no.

```typescript
switch (code) {
  case 200:
  case 204:
    print("ok")
    break
  case 404:
    print("missing")
    break
  default:
    print("error")
}
```

```canoa
match (code) {
  200 | 204 => {
    print("ok")
  }
  404 => {
    print("missing")
  }
  _ => {
    print("error")
  }
}
```

### `ts-pre-increment`

- `++x` or `--x` as a statement: "`++` and `--` stand after the place: `<x>++`." Fix: write `<x>++` or `<x>--`. Safe: yes.
- `++` or `--` inside an expression: `y = x++`, `f(++i)`: "`++` and `--` are statements, and give no value. Write `<x>++` on a line of its own, then use `<x>`."

TypeScript (statement): `++count`

Canoa: `count++`

TypeScript (expression): `const next = ++count`

Canoa: by hand: `count++` then `const next = count`

### `ts-assign-value`

- `=` inside an expression: `a = b = 0`, `if (x = f())`: "An assignment is a statement, and gives no value. Write each assignment on a line of its own." Fix: for an expression statement `a = b = ... = e` whose targets are all names: one assignment for each target, from the last to the first, each on its own line (`b = e`, then `a = b`). Safe: yes when every target is a name.

```typescript
low = high = 0
```

```canoa
high = 0
low = high
```

### `ts-dropped-value`

- `a + b` alone on a line; a line that starts with `+`, `-`, `(` or `[`: "This line computes a value and drops it." For a line that starts with `+`, `-`, `(` or `[`, also: "To continue the line above, end that line with the operator." Fix: for a line that starts with `+` or `-`, when the line above ends a statement: move the operator to the end of the line above. Safe: no.

```typescript
const total = price
  + tax
```

```canoa
const total = price +
  tax
```

### `ts-dropped-result`

- `save(todo)` as a statement, when `save` gives a `Result`: "`<call>` can fail and its result is dropped. Write `try <call>`, handle it with `match`, or drop it on purpose: `_ = <call>`." Fix: two fixes: insert `try `; insert `_ = `. Safe: no.
- `1 => await save(todo)`, an arm of a `match` statement that drops a `Result`: "`<call>` can fail and its result is dropped. Write `try <call>`, handle it with `match`, or drop it on purpose in a block: `{ _ = <call> }`." Fix: two fixes: insert `try `; write `{ _ = ` before the arm and ` }` after it. Safe: no.

TypeScript (statement): `save(todo)`

Canoa: `try save(todo)`

TypeScript (arm): `1 => await save(todo)`

Canoa: `1 => try await save(todo)`

## Expressions

### `ts-lambda-parens`

- `x => e`, `async x => e`: "The parameters of a lambda take parentheses: `(<x>) => ...`." Fix: insert `(` before the parameter and `)` after it. Safe: yes.

TypeScript: `xs.map(x => x * 2)`

Canoa: `xs.map((x) => x * 2)`

### `ts-lambda-record`

- `(t) => { ...t, done: true }`: "`{` after `=>` starts a block. A record result takes parentheses: `=> ({ ... })`." Fix: put the record in parentheses. Safe: yes.

TypeScript: `todos.map((t) => { ...t, done: true })`

Canoa: `todos.map((t) => ({ ...t, done: true }))`

### `lambda-parameter`

- `(x = 0) => x`; `&`, `...` or `?` on a lambda parameter: "A lambda parameter is a name or a pattern, with an optional type."

TypeScript: `const inc = (x = 0) => x + 1`

Canoa: by hand: `const inc = (x: int) => x + 1`

### `lambda-result-type`

- `(x): int => x + 1`: "A lambda takes its result type from its use. Remove `: T`." Fix: delete `:` and the type. Safe: no.

TypeScript: `xs.map((x): int => x + 1)`

Canoa: `xs.map((x) => x + 1)`

### `ts-tagged-template`

- ``html`<p>${x}</p>` `` with a name that is not a target tag; ``String.raw`C:\dir` `` and ``styled.div`color: red` `` with a member access: "Canoa has no tagged template. Call a function with the values." With the tag `String.raw` (the Name `String`, `.` and the Word `raw`): "Canoa 0.1 has no raw strings. Write the escapes."

TypeScript: ``const q = sql`select ${id}` ``

Canoa: by hand: `const q = sql("select ?", id)`

TypeScript (`String.raw`): ``const path = String.raw`C:\dir` ``

Canoa: by hand: `const path = "C:\\dir"`

### `ts-ternary-dot`

- `c ?.A : .B`: "`?.` is the optional access. Put a space between `?` and `.`: `<c> ? .<A> : ...`." Fix: insert a space after the last `?` of the `?.`. Safe: yes.

TypeScript: `const mode = dark ?.Dark : .Light`

Canoa: `const mode = dark ? .Dark : .Light`

### `ts-arm-comma`

- an expression arm of a `match` with no comma before the next line: "The arm above needs a comma." Fix: insert `,` at the end of the arm. Safe: yes.

TypeScript: `.Circle(r) => r` with the next arm on the next line

Canoa: `.Circle(r) => r,`

### `ts-as`

- `<T>x` where an operand starts: "A type assertion is written `<x> as <T>`, and is for TypeScript values only." Fix: write `<x> as <T>`. Safe: no.
- `x as const`: "Canoa has no `as const`: a `const` binding is read-only as a whole, and a literal keeps its own type." Fix: delete `as const`. Safe: no.
- `x as T` on a Canoa value: "`as` does not convert a Canoa value. Convert with a call: `int(x)`, `float(x)`, `string(x)`; from `float` to `int` write `Math.floor`, `Math.ceil`, `Math.round` or `Math.trunc`." Fix: when the type of `x` is `T`: delete `as T`. Safe: yes.

TypeScript (`<T>x`): `const el = <Element>node`

Canoa: `const el = node as Element`

TypeScript (`as const`): `const sizes = [1, 2, 3] as const`

Canoa: `const sizes = [1, 2, 3]`

TypeScript (Canoa value): `const n = count as int`

Canoa: `const n = count`

### `ts-generic-lambda`

- `<T>(x: T) => x`, `<K, V>(k: K, v: V) => v`, `<T = int>(x: T) => x`, `<const T>(x: T) => x`, also after `async`: "Canoa has no generic lambda. Write a generic `fn`: `fn <name><<tparams>>(<params>) { ... }`."

TypeScript: `const id = <T>(x: T) => x`

Canoa: by hand: `fn id<T>(x: T): T { return x }`

### `ts-typeof`

- `typeof x` where an operand starts: "Every type is known when compiling, so Canoa has no `typeof`. For an enum write `<x> is .Variant`, or `match`."

TypeScript: `if (typeof x == "string") { }`

Canoa: by hand: `if (x is .Text) { }`

### `ts-instanceof`

- `x instanceof T`: "Every type is known when compiling, so Canoa has no `instanceof`. For an enum write `<x> is .Variant`, or `match`."

TypeScript: `if (shape instanceof Circle) { }`

Canoa: by hand: `if (shape is .Circle) { }`

### `ts-undefined`

- the value `undefined`: "Canoa has one absent value: `null`." Fix: write `null`. Safe: yes.
- the type `undefined` alone, outside a union: "Canoa has one absent value, `null`, and an optional type is written `T?`."

TypeScript: `let name: string? = undefined`

Canoa: `let name: string? = null`

### `ts-truthy`

- `if (x)`, `while (x)`, `!x`, `!!x`, `c ? a : b`, when `x` is not a `bool`: "`<x>` is a `<type>`, not a `bool`." with the form of its type: "Write `<x> != null`." (optional), "Write `<x> != 0`." (number), "Write `!<x>.isEmpty`." (string), "Write `<x>.length > 0`." (array) Fix: write the form of the message; for `!x` its opposite (`x == null`, `x == 0`, `x.isEmpty`, `x.length == 0`); for `!!x` the form for `x`. Safe: yes when the type is `int`, a whole-number type `i8` to `u64`, or `string`.

TypeScript: `if (count) { print(count) }`

Canoa: `if (count != 0) { print(count) }`

### `ts-or-default`

- `a || b` when `a` is not a `bool`: "`||` takes `bool` values. For a default when `<a>` is `null`, write `<a> ?? <b>`." Fix: when `a` is optional: write `??` in place of `||`. Safe: no.

TypeScript: `const label = name || "anonymous"`

Canoa: `const label = name ?? "anonymous"`

### `ts-and-guard`

- `a && a.b` when `a` is optional: "`&&` takes `bool` values. Read through an optional with `?.`: `<a>?.<b>`." Fix: when the right operand starts with the path `a` and a member: write that operand with `?.` after `a`. Safe: no.
- `ok && run()` as a statement: "`&&` is not a statement. Write `if (<c>) { <e> }`." Fix: write `if (<c>) { <e> }`. Safe: yes when `c` is a `bool`.

TypeScript (path): `const city = user && user.address`

Canoa: `const city = user?.address`

TypeScript (statement): `ready && start()`

Canoa: `if (ready) { start() }`

### `ts-method-value`

- `xs.map(s.trim)`, `const f = todo.toggle`: "`<name>` is a method. Call it, or write a lambda: `(x) => x.<name>()`." Fix: write the lambda. Safe: no.

TypeScript: `const clean = names.map(trimmed.trim)`

Canoa: `const clean = names.map((x) => x.trim())`

### `ts-kind`

- `shape.kind == "circle"`, `match (shape.kind)`: "An enum has no `kind` field. Test with `<q> is .Variant`, or use `match (<q>)`." Fix: for `<q>.kind == "<s>"` or `!=`, when exactly one variant has the name `<s>` or `<s>` with its first letter in upper case: write `<q> is .<V>` or `!(<q> is .<V>)`. Safe: no.

TypeScript: `if (shape.kind == "circle") { }`

Canoa: `if (shape is .Circle) { }`

### `ts-enum-text`

- `filter == "all"`, `let f: Filter = "all"`: "`<enum>` is an enum: write `.<V>`. For text from outside: `<enum>.from(text)`." Fix: write `.<V>`, the variant whose raw value is the literal. Safe: yes.

TypeScript: `let mode: Mode = "light"`

Canoa: `let mode: Mode = .Light`

### `ts-bare-variant`

- `Circle(2.0)`, `Active`: "`<V>` is a variant of `<enum>`: write `.<V>`." Fix: insert `.` before the name when the place expects `<enum>`; else insert `<enum>.`. Safe: yes when exactly one enum in scope has the variant.

TypeScript: `const s: Shape = Circle(2.0)`

Canoa: `const s: Shape = .Circle(2.0)`

### `ts-variant-no-type`

- `const s = .Circle(2.0)`: "Cannot tell which enum `.<V>` belongs to. Write `<enum>.<V>`." Fix: insert `<enum>` before the `.`. Safe: yes when exactly one enum in scope has the variant.

TypeScript: `const s = .Circle(2.0)`

Canoa: `const s = Shape.Circle(2.0)`

### `ts-narrow-lost`

- a test of a top-level `let`, then a call, then a use: "`<q>` can change in the call to `<f>`. Take a `const` first: `const <name> = <q> ?? return`."

TypeScript: `if (current != null) { log("hi"); print(current.name) }`

Canoa: by hand: `const user = current ?? return; log("hi"); print(user.name)`

## Operators

### `ts-strict-equal`

- `===`, `!==`: "Canoa has one equality, and it compares by content: write `<op>`." (`<op>` is `==` or `!=`) Fix: replace the operator. Safe: yes.

TypeScript: `if (a === b) { }`

Canoa: `if (a == b) { }`

### `ts-compound-assign`

- `x **= y`, `x &&= y`, `x ||= y`: "Canoa has no `<op>`. Write `<x> = <x> <binop> <y>`." Fix: write `<x> = <x> <binop> <y>`, with parentheses by rule 1 of section 2.6. Safe: yes when the left side is a name or a path of names.

TypeScript: `total **= 2`

Canoa: `total = total ** 2`

### `ts-unary-plus`

- `+x`, `+s` where it does not start an expression statement: "Canoa has no prefix `+`. Remove it. To read a number from text write `int.parse(s)` or `float.parse(s)`." Fix: delete the `+`. Safe: no.

TypeScript: `const n = +count`

Canoa: `const n = count`

### `ts-unary-power`

- `-2 ** 2`, `-x ** 2`, `await a ** b`: "A prefix operator before `**` needs parentheses: `(-x) ** 2` or `-(x ** 2)`." Fix: two fixes: `(<prefix expr>) ** <b>`; `<op>(<operand> ** <b>)`. Safe: no.

TypeScript: `const y = -x ** 2`

Canoa: `const y = (-x) ** 2`

### `ts-in`

- `k in o`: "Canoa has no `in`. Test a key with `m.has(k)`, and an element with `xs.includes(x)`."

TypeScript: `if ("id" in ages) { }`

Canoa: by hand: `if (ages.has("id")) { }`

### `ts-plus-text`

- `"n = " + n`, `"" + x`: "`+` never converts a number to text. Write a template `` `${n}` `` or `string(n)`." Fix: write one template for the chain of `+` (below). Safe: yes when every part that is not a `string` is an `int` or a `float`.

TypeScript: `const line = "n = " + n`

Canoa: ``const line = `n = ${n}` ``

### `ts-chain-compare`

- `a < b < c`: "`a < b < c` compares a `bool`. Write `a < b && b < c`." Fix: write `<a> < <b> && <b> < <c>`, with the operators as written. Safe: no.

TypeScript: `if (0 < i < n) { }`

Canoa: `if (0 < i && i < n) { }`

### `ts-bit-int`

- `x & 1`, `x >> 1`, `1 << n`, `~x` on an `int`: "Bit operators take a whole-number type of fixed width, `i8` to `u64`, and `int` is not one: `i32(<x>) & 1`."

TypeScript: `const odd = n & 1`

Canoa: by hand: `const odd = i32(n) & 1`

### `ts-bit-trunc`

- `x | 0`, `~~x` on a `float`: "To drop the fraction write `Math.trunc(<x>)`." Fix: write `Math.trunc(<x>)`. Safe: no.

TypeScript: `const whole = price | 0`

Canoa: `const whole = Math.trunc(price)`

### `ts-unsigned-shift`

- `x >>> n`, `x >>>= n`, `x >>> 0`: "Canoa has no `<op>`. On an unsigned type, `u8` to `u64`, `>>` shifts in zeros: `u32(x) >> n`." For `x >>> 0` on a `float`, the message of `ts-bit-trunc`.

TypeScript: `const half = hash >>> 1`

Canoa: by hand: `const half = u32(hash) >> 1`

## Classes and objects

### `ts-class`

- `class Name ... { ... }`, with `export`, `abstract`, `extends` and `implements`: "Canoa has no classes. Data is a record type, `type <Name> = { ... }`, and its functions go in `impl <Name> { fn <m>(self) { ... } }`." Fix: the record and `impl` of section 8.1. Safe: no.

```typescript
export class Counter {
  count: int = 0
  label: string = "clicks"
  increment(): void { this.count = this.count + 1 }
  text(): string { return `${this.label}: ${this.count}` }
}
```

```canoa
export type Counter = { count: int = 0, label: string = "clicks" }
impl Counter {
  fn increment(&self): void { self.count = self.count + 1 }
  fn text(self): string { return `${self.label}: ${self.count}` }
}
```

### `ts-modifier`

- `readonly` before a field, a parameter or a type: "A `const` binding is read-only as a whole, so Canoa has no `readonly`. Remove it." Fix: delete the word. Safe: yes.
- `private`: "A declaration without `export` is private to its module, so Canoa has no `private`. Remove it." Fix: delete the word. Safe: yes.
- `protected`: "Canoa has no subclasses, so it has no `protected`. Remove it." Fix: delete the word. Safe: yes.
- `static`: "A function of an `impl` without `self` is static, so Canoa has no `static`. Remove it." Fix: delete the word. Safe: yes.
- `abstract`: "Canoa has no abstract types or functions: a function has a body, and a type is a record or an enum. Remove `abstract`." Fix: delete the word. Safe: yes.
- `declare`: "A TypeScript name is declared with `extern`, `extern fn <name>(...): T`, or imported from `ts:global`." Fix: before a `fn` or `function` without a body: replace `declare` with `extern`, and `function` with `fn`; otherwise none. Safe: no.
- `namespace Name { ... }`, `module Name { ... }`: "A file is a module, so Canoa has no `<word>`. Put the declarations in a file of their own and import it."

TypeScript (`readonly`): `type Point = { readonly x: float, readonly y: float }`

Canoa: `type Point = { x: float, y: float }`

TypeScript (`private`): `private fn helper(): int { return 1 }`

Canoa: `fn helper(): int { return 1 }`

TypeScript (`protected`): `protected fn helper(): int { return 1 }`

Canoa: `fn helper(): int { return 1 }`

TypeScript (`static`): `impl Todo { static fn empty(): Todo { return { title: "", done: false } } }`

Canoa: `impl Todo { fn empty(): Todo { return { title: "", done: false } } }`

TypeScript (`abstract`): `abstract fn area(): float { return 0.0 }`

Canoa: `fn area(): float { return 0.0 }`

TypeScript (`declare`): `declare function fetchJson(url: string): string`

Canoa: `extern fn fetchJson(url: string): string`

TypeScript (`namespace`): `namespace geometry { export fn area(): float { return 0.0 } }`

Canoa: by hand: the file `geometry.cn` with `export fn area(): float { return 0.0 }`

### `ts-decorator`

- a mark with the form of a TypeScript decorator (`grammar.md`, section 5.3, rule 5) before a declaration or a parameter, in a user file: `@memoize`, `@Injectable()`, `@a.b(x)`: "Canoa has no decorators. Call the function on the value: `<call>(value)`."

TypeScript: `@memoize fn fib(n: int): int { ... }`

Canoa: by hand: `fn fib(n: int): int { ... }`, and `memoize(fib)` where the value is used

### `ts-this`

- `this`: "Canoa has no `this`. Write `self`." Fix: write `self`. Safe: yes in the body of a function of an `impl` whose first parameter is `self` or `&self`; no elsewhere.

TypeScript: `fn done(self): bool { return this.done }`

Canoa: `fn done(self): bool { return self.done }`

### `ts-new`

- `new X(...)` on a Canoa type other than `Array`: "`new` is for TypeScript values. A Canoa value is built without it: `<X>(...)`, and a record with a literal `{ ... }`." Fix: for `Map`, `Set` and `Error`: delete `new`. Safe: yes.

TypeScript: `const seen = new Set<string>()`

Canoa: `const seen = Set<string>()`

### `ts-no-self`

- `todo.toggle()` when `toggle` has no `self`: "`<name>` has no `self` parameter, so it is called as `<T>.<name>(...)`. To make it a method, write `self` or `&self` first." Fix: write `<T>.<name>(<q>, ...)` when the first parameter has the type of `<q>`, else `<T>.<name>(...)`. Safe: no.

TypeScript: `todo.toggle()`

Canoa: `Todo.toggle(todo)`

### `ts-self-change`

- `self.done = true` in a function with `self`: "Write `&self` to change `self`." Fix: replace `self` with `&self` in the signature. Safe: no.

TypeScript: `fn finish(self) { self.done = true }`

Canoa: `fn finish(&self) { self.done = true }`

### `ts-const-change`

- `const o = { ... }; o.n = 1`; `const xs = [...]; xs.push(1)`: "`<name>` is a `const`. Declare it with `let` to change it." Fix: replace `const` with `let` in the declaration. Safe: yes when the `const` is local and code after each of its changes reads it; else no, because `dead-change` (`values-and-ownership.md`, section 8.8) then reports a change.

TypeScript: `const xs: int[] = []; xs.push(1); print(xs)`

Canoa: `let xs: int[] = []; xs.push(1); print(xs)`

### `ts-param-change`

- `fn add(xs: T[]) { xs.push(x) }`; `p.x = 1` for a parameter `p`: "`<name>` is a parameter, and parameters are read-only. Write `&<name>` to change the caller's value, or copy it: `let t = <name>`." Fix: insert `&` before the parameter, and before the argument of each call of the function in the same file. Safe: no.

TypeScript: `fn add(xs: int[], x: int) { xs.push(x) }`

Canoa: `fn add(&xs: int[], x: int) { xs.push(x) }`

### `ts-missing-amp`

- `add(xs)` for an `&` parameter: "`<parameter>` is an `&` parameter. Write `&<expr>`." Fix: insert `&` before the argument. Safe: yes when the argument is a place whose root can change.

TypeScript: `add(names, "Ann")`

Canoa: `add(&names, "Ann")`

### `ts-loop-copy`

- `for (const t of todos) { t.done = true }`: "`<t>` is a copy of the element. Write `for (&<t> of <xs>)` to change the elements." Fix: replace `const` with `&` in the head. Safe: yes when `<xs>` is a place whose root can change.
- `todos.forEach((t) => { t.done = true })`: "`<t>` is a copy of the element. Write `for (&<t> of <xs>)` to change the elements." Fix: write `for (&<t> of <xs>) <block>` when the body of the lambda is a block with no `return`. Safe: no.

TypeScript: `for (const t of todos) { t.done = true }`

Canoa: `for (&t of todos) { t.done = true }`

### `ts-copy-change`

- `let t = todos[0]; t.done = true`, and `t` is not read again: "This changes a copy of `<place>`, and the copy is not used afterwards. To change the element write `<place>.<field> = <value>`." Fix: the fix of `dead-change`: replace the target with the place. Safe: yes when the `let` has no other use.

TypeScript: `let first = todos[0]; first.done = true`

Canoa: `let first = todos[0]; todos[0].done = true`

### `ts-record-no-type`

- `const todo = { ... }; todos.push(todo)`: "Write the type where it is made: `const <name>: <T> = { ... }`." Fix: insert `: <T>` after the name. Safe: no.

TypeScript: `const todo = { title: "a", done: false }; todos.push(todo)`

Canoa: `const todo: Todo = { title: "a", done: false }; todos.push(todo)`

### `ts-delete`

- `delete o.k`: "A record has fixed fields, so Canoa has no `delete`. Keep the keys in a `Map` and write `m.delete(k)`."

TypeScript: `delete config.debug`

Canoa: by hand: `options.delete("debug")`, with `options` a `Map<string, bool>`

### `ts-object-keys`

- `Object.keys(o)`, `Object.values(o)`, `Object.entries(o)`; `o[key]` on a record: "A record has fixed fields: read them by name, `o.title`. For keys known at run time use a `Map`."

TypeScript: `for (const k of Object.keys(todo)) { }`

Canoa: by hand: `print(todo.title)`

### `ts-object-assign`

- `Object.assign(a, b)`: "Canoa builds a new record with a spread: `{ ...a, ...b }`." Fix: for `Object.assign({}, a, ...)` whose first argument is `{}`: write `{ ...a, ... }`. Safe: no.

TypeScript: `const next = Object.assign({}, todo, change)`

Canoa: `const next = { ...todo, ...change }`

### `ts-object-freeze`

- `Object.freeze(o)`: "A `const` binding protects the whole value, so Canoa has no `freeze`: `const o = ...`." Fix: write `<o>`. Safe: no.

TypeScript: `const limits = Object.freeze(defaults)`

Canoa: `const limits = defaults`

### `ts-object-fromentries`

- `Object.fromEntries(entries)`: "A table built from pairs is a `Map`: `Map(<entries>)`." Fix: write `Map(<entries>)`. Safe: no.

TypeScript: `const ages = Object.fromEntries(pairs)`

Canoa: `const ages = Map(pairs)`

### `ts-object-is`

- `Object.is(a, b)`: "Canoa compares by content: `a == b`." Fix: write `<a> == <b>`. Safe: no.

TypeScript: `if (Object.is(a, b)) { }`

Canoa: `if (a == b) { }`

### `ts-object-groupby`

- `Object.groupBy(xs, f)`, `Map.groupBy(xs, f)`: "Canoa 0.1 has no `groupBy`. Fill a `Map` in a loop: `m.get(k)!.push(x)`."

TypeScript: `const byDay = Object.groupBy(events, (e) => e.day)`

Canoa: by hand: a `let byDay: Map<string, Event[]> = Map()`, then a loop

### `ts-object-proto`

- `Object.create`, `Object.defineProperty`, `Object.getPrototypeOf`, `Object.setPrototypeOf`, `Object.getOwnPropertyNames`, `Object.hasOwn`, `o.hasOwnProperty(k)`: "Canoa has no prototypes, and a record has fixed fields. For keys known at run time use a `Map` and `m.has(k)`."

TypeScript: `if (o.hasOwnProperty("id")) { }`

Canoa: by hand: `if (fields.has("id")) { }`, with `fields` a `Map`

### `ts-structured-clone`

- `structuredClone(x)`: "A binding has its own value, so a copy is a binding: `const b = a`." Fix: write `<x>`. Safe: yes.

TypeScript: `const copy = structuredClone(todo)`

Canoa: `const copy = todo`

## Modules

### `ts-export-default`

- `export default` before an item: "Canoa has no default export. Export the item by its name: `export <item>`." Fix: delete `default`. Safe: yes.
- `export default` before an expression: "Canoa has no default export. Give the value a name and export it: `export const <name>: <T> = ...`."

TypeScript: `export default fn main() { print("hi") }`

Canoa: `export fn main() { print("hi") }`

### `ts-import-default`

- `import x from "./m"`, `import x, { y } from "./m"` from a Canoa module: "Canoa has no default import. Import the names: `import { <x> } from \"<m>\"`." Fix: when `<m>` exports a name `<x>`: write `{ <x> }` in place of `<x>` (joined with the named imports when there are some). Safe: no.

TypeScript: `import Todo from "./todo"`

Canoa: `import { Todo } from "./todo"`

### `ts-import-type`

- `import type { T } from "./m"`, `import type * as m from "./m"`, `export type { T } from "./m"`: "A type is imported like a value: `import { <T> } from \"<m>\"`." Fix: delete `type`. Safe: yes.

TypeScript: `import type { Todo } from "./todo"`

Canoa: `import { Todo } from "./todo"`

### `ts-export-star`

- `export * from "./m"`, `export * as m from "./m"`: "Canoa has no `export *`. List the names: `export { <names> } from \"<m>\"`." For `export * as <m>`: "Canoa has no `export * as <m>`. List the names, `export { <names> } from \"<m>\"`, or import the module where it is used: `import * as <m> from \"<m>\"`." Fix: for `export *`: write `{ <names> }`, the names that `<m>` exports, in the order of its summary. Safe: no.

TypeScript: `export * from "./todo"`

Canoa: `export { Todo, newTodo } from "./todo"`

### `ts-import-folder`

- `import { a } from "./models"` where `models` is a folder: "An import names a file, not a folder: `\"<specifier>/<file>\"`." Fix: when the folder holds `index.cn` or `index.canoa`: append `/index`. Safe: yes.

TypeScript: `import { Todo } from "./models"`

Canoa: `import { Todo } from "./models/index"`

### `ts-import-extension`

- `import { a } from "./todo.js"`, `"./todo.ts"`: "An import names the module by its path, without `.js`: `\"<path>\"`." Fix: delete the ending. Safe: yes.

TypeScript: `import { Todo } from "./todo.js"`

Canoa: `import { Todo } from "./todo"`

### `ts-require`

- `require("./m")`, `const x = require("./m")`: "Canoa has no `require`. Write `import { <name> } from \"<m>\"` at the top of the file."

TypeScript: `const fs = require("./files")`

Canoa: by hand: `import { readText } from "./files"`

## Async

### `ts-promise`

- `Promise<T>` in a type: "An `async fn` writes the awaited type, `: <T>`, and a running call is a `Task<<T>>`." Fix: in the result type of an `async fn`: write `<T>`; elsewhere: write `Task<<T>>`. Safe: yes in the result type of an `async fn`; no elsewhere.

TypeScript: `async fn load(id: int): Promise<string> { return "" }`

Canoa: `async fn load(id: int): string { return "" }`

### `ts-floating-call`

- `load()` when `load` is `async`, with neither `await` nor `spawn`: "An async call needs `await`, or `spawn` to run it with no wait." In a top-level initializer outside every lambda, also: "A top-level initializer cannot wait for a task or start one. Do it in `main`." Fix: two fixes: insert `await `; insert `spawn `; the note says where each is offered. Safe: no.

TypeScript: `save(todo)`

Canoa: `await save(todo)`

### `ts-await-sync`

- `await` outside an `async fn`, an `async` lambda and a `test` block: "`await` stands only in an `async fn`, an `async` lambda or a `test` block." Fix: insert `async ` before the `fn` or the lambda that holds the `await`. Safe: no.

TypeScript: `fn main() { await save(todo) }`

Canoa: `async fn main() { await save(todo) }`

### `ts-then`

- `load().then(...)`, `.catch(...)`, `.finally(...)` on an async call: "Canoa has no `.then`. Wait for the result: `const r = await <call>`."

TypeScript: `load(1).then((page) => print(page))`

Canoa: by hand: `const page = await load(1); print(page)`

### `ts-promise-all`

- `Promise.all([a(), b()])`: "Wait for several tasks with `await Task.all([spawn a(), spawn b()])`; for tasks of different types, `spawn` each, then `await` each." Fix: when the argument is an array literal of async calls: write `Task.all([spawn a(), spawn b()])`. Safe: no.

TypeScript: `const pages = await Promise.all([load(1), load(2)])`

Canoa: `const pages = await Task.all([spawn load(1), spawn load(2)])`

### `ts-promise-value`

- `new Promise(...)`, `Promise.resolve(x)`, `Promise.reject(e)`, `Promise.race(...)`, `Promise.allSettled(...)`, `Promise.any(...)`: "Canoa has no `Promise` values. An `async fn` returns its value, and `spawn` makes a running `Task<T>`." With a note for `race`: "`Task.race` comes in a later release."

TypeScript: `return Promise.resolve(0)`

Canoa: by hand: `return 0` in an `async fn`

### `ts-for-await`

- `for await (const x of xs) { ... }`: "Canoa 0.1 has no async loop. Await each task in a plain `for`: `for (const t of tasks) { const x = await t }`."

TypeScript: `for await (const page of pages) { print(page) }`

Canoa: by hand: `for (const task of tasks) { print(await task) }`

## Errors

### `ts-throw`

- `throw expr`: "Canoa has no exceptions. A failure is a value: `return .Err(Error(<m>))`. For a bug that must stop the program: `trap(<m>)`." Fix: when the expression is `new Error(<m>)` or `Error(<m>)`, and the enclosing `fn` writes the result type `Result<<T>, Error>`: write `return .Err(Error(<m>))`. Safe: no.

TypeScript: `throw new Error("port must be above 0")`

Canoa: `return .Err(Error("port must be above 0"))`

### `ts-try-catch`

- `try { ... } catch (e) { ... }`, with or without `finally`: "Canoa has no `try ... catch`. `try f()` passes a failure to the caller; to handle it here write `match (f()) { .Ok(x) => ..., .Err(e) => ... }`."

TypeScript: `try { save(todo) } catch (e) { print(e) }`

Canoa: by hand: `match (save(todo)) { .Ok(_) => {} .Err(e) => { print(e) } }`

### `ts-finally`

- `try { ... } finally { ... }`: "Canoa 0.1 has no `finally`. Write the code after the block, and before each `return` in it." With a note: "`defer` comes in a later release."

TypeScript: `try { work() } finally { close() }`

Canoa: by hand: `work()` then `close()`

### `ts-try-error`

- `try f()` when `f` fails with another error type: "`<f>` fails with `<E2>`, and this function fails with `<E>`. Convert: `try <call>.mapErr((e) => ...)`." Fix: insert `.mapErr((e) => e)` after the operand of `try`, with parentheses by rule 1 of section 2.6. Safe: no.

TypeScript: `const config = try json.decode<Config>(text)` in a `fn` that fails with `ApiError`

Canoa: `const config = try json.decode<Config>(text).mapErr((e) => e)`, then by hand: `.mapErr((e) => ApiError.BadJson(string(e)))`

### `ts-try-no-result`

- `try f()` in a function that returns no `Result`, in a `test` block, or in a top-level initializer: "`try` returns the error from this function, so the function must return `Result`. Or handle the failure here with `match`."

TypeScript: `fn main() { const c = try load() }`

Canoa: by hand: `fn main() { match (load()) { .Ok(c) => { print(c) } .Err(e) => { print(e) } } }`

### `ts-error-stack`

- `e.stack`, `e.cause` on an `Error`: "An `Error` has a `name` and a `message`, and no `<member>`."

TypeScript: `print(e.stack)`

Canoa: by hand: `print(e.message)`

## Numbers

### `ts-int-division`

- `xs[n / 2]`, `const half: int = n / 2`: "`/` gives a `float`. Write `n.div(2)` (toward zero) or `Math.floor(n / 2)` (down)." Fix: two fixes: `<a>.div(<b>)`; `Math.floor(<a> / <b>)`. Safe: no.

TypeScript: `const mid = xs[xs.length / 2]`

Canoa: `const mid = xs[xs.length.div(2)]`

### `ts-int-then-float`

- `let total = 0`, then `total += 1.5`: "`<name>` is an `int` because it starts as `<literal>`. Start it as `0.0`." Fix: write the literal of the declaration with `.0`. Safe: no.

TypeScript: `let total = 0; total += 1.5`

Canoa: `let total = 0.0; total += 1.5`

### `ts-parse-number`

- `parseInt(s)`, `Number.parseInt(s)`, `parseFloat(s)`, `Number.parseFloat(s)`, `Number(x)`: "`int.parse(s)` and `float.parse(s)` read the whole text, and give `null` when it is not a number." For `Number(x)` on a number: "A number converts with a call of its type: `float(<x>)`." Fix: `parseInt(<s>)` and `parseInt(<s>, 10)`: write `int.parse(<s>)`; `parseFloat(<s>)` and `Number(<s>)` on a `string`: write `float.parse(<s>)`; `Number(<x>)` on a number: write `float(<x>)`. Safe: no.

TypeScript: `const port = parseInt(text)`

Canoa: `const port = int.parse(text)`

### `ts-to-string`

- `String(x)`; `x.toString()` on a type that is not an array and not `string`: "The text of a value is `string(<x>)`, or a template: `` `${<x>}` ``." Fix: write `string(<x>)`. Safe: yes when the type of `x` is `int`, `float`, `bool` or `string`.

TypeScript: `const label = count.toString()`

Canoa: `const label = string(count)`

### `ts-number-isnan`

- `isNaN(x)`, `Number.isNaN(x)`: "A NaN test is a method: `<x>.isNaN()`." Fix: write `<x>.isNaN()`, with parentheses by rule 1 of section 2.6. Safe: yes when the type of `x` is `int` or `float`.

TypeScript: `if (Number.isNaN(ratio)) { }`

Canoa: `if (ratio.isNaN()) { }`

### `ts-number-isfinite`

- `isFinite(x)`, `Number.isFinite(x)`: "A finite test is a method: `<x>.isFinite()`." Fix: write `<x>.isFinite()`, with parentheses by rule 1 of section 2.6. Safe: yes when the type of `x` is `int` or `float`.

TypeScript: `if (isFinite(ratio)) { }`

Canoa: `if (ratio.isFinite()) { }`

### `ts-number-isinteger`

- `Number.isInteger(x)`: "An `int` is always whole. For a `float` write `x.isFinite() && x % 1 == 0`." Fix: on a `float`: write `<x>.isFinite() && <x> % 1 == 0`, in parentheses by rule 1 of section 2.6. Safe: no.

TypeScript: `if (Number.isInteger(ratio)) { }`

Canoa: `if (ratio.isFinite() && ratio % 1 == 0) { }`

### `ts-number-issafeinteger`

- `Number.isSafeInteger(x)`: "Every `int` is safe: it holds 53 bits and traps on overflow."

TypeScript: `if (Number.isSafeInteger(n)) { }`

Canoa: by hand: remove the test

### `ts-number-safe-limits`

- `Number.MAX_SAFE_INTEGER`, `Number.MIN_SAFE_INTEGER`: "The limits of `int` are `int.MAX` and `int.MIN`." Fix: write `int.MAX` or `int.MIN`. Safe: yes.

TypeScript: `let low = Number.MAX_SAFE_INTEGER`

Canoa: `let low = int.MAX`

### `ts-number-epsilon`

- `Number.EPSILON`, `Number.MAX_VALUE`: "The constants of `float` are `float.EPSILON` and `float.MAX`." Fix: write `float.EPSILON` or `float.MAX`. Safe: yes.

TypeScript: `if (Math.abs(a - b) < Number.EPSILON) { }`

Canoa: `if (Math.abs(a - b) < float.EPSILON) { }`

### `ts-number-min-value`

- `Number.MIN_VALUE`: "Canoa 0.1 has no constant for the smallest positive `float`. Write the literal `5e-324`."

TypeScript: `const tiny = Number.MIN_VALUE`

Canoa: by hand: `const tiny = 5e-324`

### `ts-nan`

- `NaN`, `Number.NaN`: "A NaN is `float.NaN`." Fix: write `float.NaN`. Safe: yes.

TypeScript: `let best = NaN`

Canoa: `let best = float.NaN`

### `ts-infinity`

- `Infinity`, `Number.POSITIVE_INFINITY`, `Number.NEGATIVE_INFINITY`: "Infinity is `float.Infinity`, and `-float.Infinity` below zero." Fix: write `float.Infinity` or `-float.Infinity`. Safe: yes.

TypeScript: `let low = Infinity`

Canoa: `let low = float.Infinity`

### `ts-number-radix`

- `x.toString(radix)` on a number: "Canoa 0.1 has no text in another radix."

TypeScript: `const hex = n.toString(16)`

Canoa: by hand: a loop over the digits

### `ts-number-format`

- `x.toPrecision(p)`, `x.toExponential(d)`, `x.toLocaleString()`: "Canoa 0.1 formats a number with `x.toFixed(d)` only, and has no locale."

TypeScript: `const text = price.toPrecision(3)`

Canoa: by hand: `const text = price.toFixed(2)`

### `ts-math-pow`

- `Math.pow(a, b)`: "A power is the operator `**`: `a ** b`." Fix: write `<a> ** <b>`. Safe: no.

TypeScript: `const area = Math.pow(side, 2)`

Canoa: `const area = side ** 2`

### `ts-math-fround`

- `Math.fround(x)`: "A conversion is a call of the type: `f32(<x>)`." Fix: write `f32(<x>)`. Safe: no.

TypeScript: `const f = Math.fround(x)`

Canoa: `const f = f32(x)`

### `ts-math-imul`

- `Math.imul(a, b)`, `Math.clz32(x)`: "Multiply in a fixed-width type: `i32(a) * i32(b)`. Canoa 0.1 has no bit count."

TypeScript: `const h = Math.imul(a, 31)`

Canoa: by hand: `const h = i32(a) * i32(31)`

### `ts-math-random`

- `Math.random()`: "Canoa 0.1 has no random numbers." With a note: "`std:random` comes in a later release."

TypeScript: `const r = Math.random()`

Canoa: by hand: none in 0.1

### `ts-math-hyperbolic`

- `Math.sinh`, `cosh`, `tanh`, `asinh`, `acosh`, `atanh`, `expm1`, `log1p`: "Canoa 0.1 has no `Math.<name>`." With a note: "It comes in a later release."

TypeScript: `const y = Math.tanh(x)`

Canoa: by hand: `const y = (Math.exp(2.0 * x) - 1.0) / (Math.exp(2.0 * x) + 1.0)`

### `ts-math-f16round`

- `Math.f16round(x)`, `Math.sumPrecise(xs)`: "Canoa 0.1 has no `f16` type and no `Math.<name>`."

TypeScript: `const h = Math.f16round(x)`

Canoa: by hand: none in 0.1

### `ts-math-max-spread`

- `Math.max(...xs)`, `Math.min(...xs)`: "The largest element of an array is `xs.max()`, and the smallest `xs.min()`; both give `null` for an empty array." Fix: write `<xs>.max()` or `<xs>.min()`. Safe: no.

TypeScript: `const top = Math.max(...scores)`

Canoa: `const top = scores.max()`

## Strings

### `ts-single-quote`

- `'text'` with no scalar or two or more: "A string takes double quotes. `'c'` is one `char`." Fix: write the text in double quotes, with each `"` escaped and each `\'` written `'`. Safe: yes.

TypeScript: `const label = 'done'`

Canoa: `const label = "done"`

### `ts-regex`

- `/ab+c/g` where an operand starts: "Canoa 0.1 has no regular expressions: search with the methods of `string`, such as `includes`, `split` and `replaceAll`." With a note: "`std:regex` comes in a later release."

TypeScript: `const words = line.split(/\s+/)`

Canoa: by hand: `const words = line.split(" ")`

### `ts-char-string`

- `xs.join(',')`, `c == "a"`: "`<expr>` is a `<A>`, and a `<B>` is expected." with the form: "Write `\"<c>\"`." or "Write `'<c>'`." Fix: write the other literal form. Safe: yes.

TypeScript: `const line = names.join(',')`

Canoa: `const line = names.join(",")`

### `ts-string-length`

- `s.length`: "A `string` has no `length`, because a count reads the whole text: test with `<s>.isEmpty`, or count with `<s>.count()`." Fix: `<s>.length == 0` becomes `<s>.isEmpty`; `<s>.length > 0` and `<s>.length != 0` become `!<s>.isEmpty`; any other use becomes `<s>.count()`. Safe: yes for the two tests; no for `count()`.

TypeScript: `if (name.length == 0) { }`

Canoa: `if (name.isEmpty) { }`

### `ts-string-index`

- `s[i]`: "A `string` has no `[]`. Write `s.at(i)`, or `for (const c of s)`."

TypeScript: `const first = name[0]`

Canoa: by hand: `const first = name.at(0)`

### `ts-string-charat`

- `s.charAt(i)`: "A scalar of a string is `<s>.at(i)`, which gives `char?`." Fix: write `<s>.at(<i>)`. Safe: no.

TypeScript: `const first = name.charAt(0)`

Canoa: `const first = name.at(0)`

### `ts-string-charcodeat`

- `s.charCodeAt(i)`: "Canoa has scalars, not UTF-16 units. The code of a scalar is `<s>.at(i)?.code`." Fix: write `<s>.at(<i>)?.code`. Safe: no.

TypeScript: `const code = name.charCodeAt(0)`

Canoa: `const code = name.at(0)?.code`

### `ts-string-codepointat`

- `s.codePointAt(i)`: "The code of a scalar is `<s>.at(i)?.code`; the position counts scalars." Fix: write `<s>.at(<i>)?.code`. Safe: no.

TypeScript: `const code = name.codePointAt(0)`

Canoa: `const code = name.at(0)?.code`

### `ts-string-concat`

- `s.concat(t, ...)`: "Strings join with `+` or a template: `<s> + <t>`." Fix: write `<s> + <t> + ...`. Safe: yes when every argument is a `string`.

TypeScript: `const full = first.concat(" ", last)`

Canoa: `const full = first + " " + last`

### `ts-string-localecompare`

- `s.localeCompare(t)`: "Canoa orders strings by scalar, with no locale: `compare(<s>, <t>)`." Fix: write `compare(<s>, <t>)`. Safe: no.

TypeScript: `names.sort((a, b) => a.localeCompare(b))`

Canoa: `names.sort((a, b) => compare(a, b))`

### `ts-string-regex`

- `s.match(r)`, `s.matchAll(r)`, `s.search(r)`: "Canoa 0.1 has no regular expressions: search with the methods of `string`, such as `includes`, `split` and `replaceAll`." With a note: "`std:regex` comes in a later release."

TypeScript: `const m = text.match(pattern)`

Canoa: by hand: none in 0.1

### `ts-string-normalize`

- `s.normalize()`: "Canoa never normalizes a string, and 0.1 has no `normalize`."

TypeScript: `const key = name.normalize()`

Canoa: by hand: `const key = name`

### `ts-string-replace`

- `s.replace(a, b)`: "`replace` changes the first match only. Write `<s>.replaceAll(a, b)` for every match, or `<s>.splitOnce(a)` for the first."

TypeScript: `const out = text.replace("a", "b")`

Canoa: by hand: `const out = text.replaceAll("a", "b")`

### `ts-string-substring`

- `s.substring(a, b)`, `s.substr(a, n)`: "A part of a string is `<s>.slice(a, b)`." Fix: for `substring(<a>, <b>)`: write `slice(<a>, <b>)`; for `substr`: none. Safe: no.

TypeScript: `const head = text.substring(0, 3)`

Canoa: `const head = text.slice(0, 3)`

### `ts-string-locale-case`

- `s.toLocaleLowerCase()`, `s.toLocaleUpperCase()`: "Canoa has no locale: write `<s>.toLowerCase()` or `<s>.toUpperCase()`." Fix: write `toLowerCase()` or `toUpperCase()`. Safe: no.

TypeScript: `const key = name.toLocaleLowerCase()`

Canoa: `const key = name.toLowerCase()`

### `ts-string-tostring`

- `s.toString()`, `s.valueOf()` on a `string`: "`<s>` is already a `string`." Fix: write `<s>`. Safe: yes.

TypeScript: `const copy = name.toString()`

Canoa: `const copy = name`

### `ts-string-trimleft`

- `s.trimLeft()`, `s.trimRight()`: "Write `<s>.trimStart()` or `<s>.trimEnd()`." Fix: write `trimStart()` or `trimEnd()`. Safe: yes.

TypeScript: `const rest = line.trimLeft()`

Canoa: `const rest = line.trimStart()`

### `ts-string-wellformed`

- `s.isWellFormed()`, `s.toWellFormed()`: "A Canoa string is always well formed: `isWellFormed()` would be `true`, and `toWellFormed()` the string itself."

TypeScript: `if (name.isWellFormed()) { }`

Canoa: by hand: remove the test

### `ts-string-split-empty`

- `s.split("")` with the literal `""` and one argument: "`split(\"\")` is not the list of scalars in Canoa: write `<s>.chars()`." Fix: write `<s>.chars()`. Safe: no.

TypeScript: `const letters = word.split("")`

Canoa: `const letters = word.chars()`

### `ts-string-position-argument`

- `s.includes(t, p)`, `s.startsWith(t, p)`, `s.endsWith(t, p)`: For `includes`: "`includes` takes one argument in Canoa: write `<s>.slice(<p>).includes(<t>)`." For `startsWith`: "`startsWith` takes one argument in Canoa: write `<s>.slice(<p>).startsWith(<t>)`." For `endsWith`: "`endsWith` takes one argument in Canoa: write `<s>.slice(0, <p>).endsWith(<t>)`." Fix: for `includes`: write `<s>.slice(<p>).includes(<t>)`; for `startsWith`: write `<s>.slice(<p>).startsWith(<t>)`; for `endsWith`: write `<s>.slice(0, <p>).endsWith(<t>)`. Safe: no.
- `s.indexOf(t, p)`, `s.lastIndexOf(t, p)`: For `indexOf`: "`indexOf` takes one argument in Canoa: write `<s>.slice(<p>).indexOf(<t>)`, whose result counts from `<p>`." For `lastIndexOf`: "`lastIndexOf` takes one argument in Canoa: write `<s>.slice(0, <p> + <t>.count()).lastIndexOf(<t>)`."

TypeScript: `if (line.startsWith("#", 1)) { }`

Canoa: `if (line.slice(1).startsWith("#")) { }`

TypeScript (`indexOf`): `const i = text.indexOf("a", 2)`

Canoa: by hand: `const i = text.slice(2).indexOf("a")`, whose result counts from 2

### `ts-string-split-limit`

- `s.split(t, n)`: "`split` takes one argument in Canoa: write `<s>.split(<t>).slice(0, <n>)`." Fix: write `<s>.split(<t>).slice(0, <n>)`. Safe: no.

TypeScript: `const head = csv.split(",", 2)`

Canoa: `const head = csv.split(",").slice(0, 2)`

### `ts-string-replace-function`

- `s.replaceAll(t, f)` with a function `f`: "`replaceAll` takes the replacement as a `string` in Canoa: write `<s>.split(<t>).join(r)`, where `r` is the replacement text."

TypeScript: `const out = text.replaceAll("x", (m) => m.toUpperCase())`

Canoa: by hand: `const out = text.split("x").join("X")`

### `ts-string-fromcharcode`

- `String.fromCharCode(n)`: "Canoa has scalars, not UTF-16 units: `string(char(<n>))`." Fix: write `string(char(<n>))`. Safe: no.

TypeScript: `const a = String.fromCharCode(65)`

Canoa: `const a = string(char(65))`

### `ts-string-fromcodepoint`

- `String.fromCodePoint(n)`: "A string of one scalar is `string(char(<n>))`." Fix: write `string(char(<n>))`. Safe: yes.

TypeScript: `const smile = String.fromCodePoint(0x1F600)`

Canoa: `const smile = string(char(0x1F600))`

## Arrays and collections

### `ts-array-copywithin`

- `xs.copyWithin(...)`: "Canoa 0.1 has no `copyWithin`. Assign the elements, or exchange two with `xs.swap(i, j)`."

TypeScript: `xs.copyWithin(0, 3)`

Canoa: by hand: `xs[0] = xs[3]` and the next elements

### `ts-array-fill`

- `xs.fill(v)`: "Canoa has no `fill`. Make a new array with `Array.filled(n, v)`, or set each element: `for (&x of xs) { x = v }`." Fix: for a statement `<xs>.fill(<v>)` with one argument, `<v>` a literal or a name: write `for (&<e> of <xs>) { <e> = <v> }`, with `<e>` the new name of `x` by rule 6 of section 2.6. Safe: yes when `<xs>` is a place whose root can change.

TypeScript: `scores.fill(0)`

Canoa: `for (&x of scores) { x = 0 }`

### `ts-array-flat`

- `xs.flat()`: "Canoa has no `flat`. Join one level with `xs.flatMap((x) => x)`." Fix: for `flat()` with no argument: write `flatMap((x) => x)`. Safe: yes.

TypeScript: `const all = groups.flat()`

Canoa: `const all = groups.flatMap((x) => x)`

### `ts-array-keys`

- `xs.keys()` on an array: "The indexes of an array are a range: `0..<<xs>.length`." Fix: write `0..<<xs>.length`. Safe: yes in the head of a `for`; no elsewhere.

TypeScript: `for (const i of names.keys()) { print(i) }`

Canoa: `for (const i of 0..<names.length) { print(i) }`

### `ts-array-reduceright`

- `xs.reduceRight(f, init)`: "Canoa has no `reduceRight`. Write `<xs>.toReversed().reduce(f, init)`; the index of the callback then counts in the reversed array." Fix: write `toReversed().reduce(<f>, <init>)`. Safe: no.

TypeScript: `const s = xs.reduceRight((acc, x) => acc + x, 0)`

Canoa: `const s = xs.toReversed().reduce((acc, x) => acc + x, 0)`

### `ts-array-tolocalestring`

- `xs.toLocaleString()`: "Canoa 0.1 has no locale. Join the elements: `<xs>.join(\", \")`." Fix: write `join(", ")`. Safe: no.

TypeScript: `const text = prices.toLocaleString()`

Canoa: `const text = prices.join(", ")`

### `ts-array-tospliced`

- `xs.toSpliced(...)`: "Canoa has no `toSpliced`. Copy, then change the copy: `let ys = xs.slice()`, then `ys.splice(...)`."

TypeScript: `const ys = xs.toSpliced(1, 1)`

Canoa: by hand: `let ys = xs.slice(); ys.splice(1, 1)`

### `ts-array-tostring`

- `xs.toString()` on an array: "The text of an array with commas is `<xs>.join(\",\")`; `string(<xs>)` gives `[1, 2]`." Fix: write `join(",")`. Safe: yes when the element type is `int`, `float`, `bool` or `string`.

TypeScript: `const text = ids.toString()`

Canoa: `const text = ids.join(",")`

### `ts-array-values`

- `xs.values()` on an array: "An array is iterable itself: write `<xs>`." Fix: write `<xs>`. Safe: yes.

TypeScript: `for (const x of xs.values()) { print(x) }`

Canoa: `for (const x of xs) { print(x) }`

### `ts-array-with`

- `xs.with(i, v)`: "Canoa has no `with`. Copy, then change the copy: `let ys = xs.slice()`, then `ys[i] = v`."

TypeScript: `const ys = xs.with(0, 9)`

Canoa: by hand: `let ys = xs.slice(); ys[0] = 9`

### `ts-array-from`

- `Array.from(x)`: "Each source has its own form: `s.chars()`, `m.keys()`, `set.values()`, `Array.filled(n, v)`."

TypeScript: `const letters = Array.from(word)`

Canoa: by hand: `const letters = word.chars()`

### `ts-array-isarray`

- `Array.isArray(x)`: "Every type is known when compiling, so Canoa has no `isArray`."

TypeScript: `if (Array.isArray(x)) { }`

Canoa: by hand: remove the test

### `ts-array-of`

- `Array.of(a, b)`: "An array is a literal: `[<a>, <b>]`." Fix: write `[<a>, <b>, ...]`. Safe: yes when the arguments have one type.

TypeScript: `const xs = Array.of(1, 2, 3)`

Canoa: `const xs = [1, 2, 3]`

### `ts-array-new`

- `Array(n).fill(v)`, `new Array(n).fill(v)`: "An array of `n` copies of a value is `Array.filled(<n>, <v>)`." Fix: write `Array.filled(<n>, <v>)`. Safe: yes.
- `new Array(n)`, `Array(n)` with no `fill`: "Canoa has no array with empty slots. Write `Array.filled(<n>, v)` with a first value."

TypeScript: `const grid = Array(9).fill(0)`

Canoa: `const grid = Array.filled(9, 0)`

### `ts-length-zero`

- `xs.length = 0`: "The length of an array is read-only. Write `<xs>.clear()`." Fix: write `<xs>.clear()`. Safe: yes.

TypeScript: `todos.length = 0`

Canoa: `todos.clear()`

### `ts-index-of`

- `xs.indexOf(x) == -1`, `!= -1`: "`indexOf` gives `null` when nothing is found: write `<call> == null`, or `<xs>.includes(<x>)`." Fix: two fixes: `== -1` becomes `== null`, `!= -1` becomes `!= null`; `!<xs>.includes(<x>)` or `<xs>.includes(<x>)`. Safe: yes for the first fix; no for the second.

TypeScript: `if (names.indexOf(name) == -1) { }`

Canoa: `if (names.indexOf(name) == null) { }`

### `ts-index-of-compare`

- `xs.indexOf(x) >= 0`, `> -1`, `< 0`: "`indexOf` gives `null` when nothing is found: write `<call> == null`, or `<xs>.includes(<x>)`." Fix: two fixes: `>= 0` and `> -1` become `!= null`, `< 0` becomes `== null`; `<xs>.includes(<x>)` or `!<xs>.includes(<x>)`. Safe: yes for the first fix; no for the second.

TypeScript: `if (names.indexOf(name) >= 0) { }`

Canoa: `if (names.indexOf(name) != null) { }`

### `ts-sort-float`

- `xs.sort((a, b) => a.price - b.price)` with a `float` key: "A comparator gives an `int`. Sort by a key: `<xs>.sortBy((p) => p.<key>)`." Fix: when the comparator is `(a, b) => a.<path> - b.<path>`: write `sortBy((<p>) => <p>.<path>)`, with `<p>` the new name of `p` by rule 6 of section 2.6. Safe: no.

TypeScript: `items.sort((a, b) => a.price - b.price)`

Canoa: `items.sortBy((p) => p.price)`

### `ts-empty-array`

- `const xs = []`: "Cannot tell the type of `[]`. Write the type: `const xs: int[] = []`."

TypeScript: `const ids = []`

Canoa: by hand: `const ids: int[] = []`

### `ts-mixed-array`

- `const xs = [1, "two"]`, then a use as an array: "The elements of this array give `<A>` and `<B>`." For a literal that became a tuple: "This literal is the tuple `[<A>, <B>]`, because its elements have different types."

TypeScript: `const row = [1, "two"]; row.map((x) => x)`

Canoa: by hand: `const row: string[] = ["1", "two"]`

### `ts-map-index`

- `m[k]`, `m[k] = v` on a `Map`: "A `Map` has no `[]`. Write `m.get(k)` or `m.set(k, v)`." Fix: a read `<m>[<k>]`: write `<m>.get(<k>)`; a statement `<m>[<k>] = <v>`: write `<m>.set(<k>, <v>)`. Safe: no.

TypeScript: `const age = ages[name]`

Canoa: `const age = ages.get(name)`

### `ts-set-keys`

- `set.keys()`, `set.entries()` on a `Set`: "The elements of a set are `<s>.values()`." Fix: for `keys()`: write `values()`. Safe: yes.

TypeScript: `for (const k of seen.keys()) { print(k) }`

Canoa: `for (const k of seen.values()) { print(k) }`

### `ts-set-operations`

- `s.union(t)`, `s.intersection(t)`, `s.difference(t)`, `s.symmetricDifference(t)`, `s.isSubsetOf(t)`, `s.isSupersetOf(t)`, `s.isDisjointFrom(t)`: "Canoa 0.1 has no set operations. Write a loop with `has` and `add`."

TypeScript: `const both = a.intersection(b)`

Canoa: by hand: a loop over `a.values()` with `b.has(x)` and `both.add(x)`

## JSON and console

### `ts-json`

- `JSON.parse(s)`, `JSON.stringify(v)` with one argument: "`json.decode<T>(s)` names the type and gives a `Result`; `json.encode(v)` writes the value. Both are in `std:json`." Fix: for `JSON.stringify(<v>)`: write `json.encode(<v>)`, with the import of rule 2 of section 2.6; for `JSON.parse`: none. Safe: no.

TypeScript: `const text = JSON.stringify(todo)`

Canoa: `const text = json.encode(todo)`, and `import * as json from "std:json"`

### `ts-json-indent`

- `JSON.stringify(v, null, n)`, `JSON.stringify(v, f)`: "Canoa 0.1 writes JSON without indentation and without a replacer: `json.encode(v)`."

TypeScript: `const text = JSON.stringify(todo, null, 2)`

Canoa: by hand: `const text = json.encode(todo)`

### `ts-console`

- `console.log(...)`, `console.info(...)`, `console.debug(...)`: "`print(x)` prints one line of text." Fix: one argument: `print(<x>)`; no argument: `print("")`; two or more: `print(<template>)` (section 15.1). Safe: yes when every argument is a `string`, an `int`, a `float` or a `bool`, except by rule 4 of section 15.1.
- `print(a, b)`: "`print` takes one value. Join the values in a template: `` print(`${a} ${b}`) ``." Fix: `print(<template>)` (section 15.1). Safe: yes when every argument is a `string`, an `int`, a `float` or a `bool`.

TypeScript: `console.log("total", total)`

Canoa: ``print(`total ${total}`)``

TypeScript (`print`): `print("total", total)`

Canoa: ``print(`total ${total}`)``

### `ts-console-assert`

- `console.assert(c, m)`: "Canoa tests a condition with `assert(c, m)`, which traps, or fails the test, when `c` is `false`." Fix: write `assert(<c>, <m>)`. Safe: no.

TypeScript: `console.assert(n > 0, "n must be positive")`

Canoa: `assert(n > 0, "n must be positive")`

### `ts-console-error`

- `console.error`, `console.warn`, `console.trace`, `console.table`, `console.dir`, `console.time`, `console.timeEnd`, `console.count`, `console.group`: "Canoa 0.1 has no portable writer for standard error: write `print(x)`. On a TypeScript target, `import { console } from \"ts:global\"` gives the TypeScript `console`." Fix: for `error` and `warn` with one argument: write `print(<x>)`. Safe: no.

TypeScript: `console.error("no file")`

Canoa: `print("no file")`

## Tooling habits

### `ts-top-level`

- a statement at the top level of a module: "A module holds declarations. Put this code in `export fn main()`." Fix: when the module has no `main`: move the statements, in order, into `export fn main() { ... }` at the place of the first one. Safe: no.

```typescript
const names = ["Ann", "Bo"]
for (const n of names) {
  print(n)
}
```

```canoa
const names = ["Ann", "Bo"]
export fn main() {
  for (const n of names) {
    print(n)
  }
}
```

### `ts-test-call`

- `test("name", () => { ... })`, `it("name", ...)` at the top level: "A test is written `test \"<name>\" { ... }`." Fix: write `test "<name>" <block>`, with the block of the lambda. Safe: yes.
- `describe(...)`, `beforeEach(...)`, `afterEach(...)`, `beforeAll(...)`, `afterAll(...)` at the top level: "Canoa has no `<name>`: write each test as `test \"name\" { ... }` at the top level, and call the set-up code in it."

```typescript
test("adds two numbers", () => {
  assertEqual(1 + 2, 3)
})
```

```canoa
test "adds two numbers" {
  assertEqual(1 + 2, 3)
}
```

### `ts-expect`

- `expect(a).toBe(b)`, `expect(a).toEqual(b)`, `expect(c).toBeTruthy()`: "Canoa checks a value with `assertEqual(<a>, <b>)` or `assert(<c>)`." Fix: `toBe` and `toEqual`: write `assertEqual(<a>, <b>)`; `toBeTruthy`: write `assert(<c>)`; any other matcher: none. Safe: no.

TypeScript: `expect(sum(1, 2)).toBe(3)`

Canoa: `assertEqual(sum(1, 2), 3)`

### `ts-use-strict`

- `"use strict"` as a statement: "A Canoa module is always strict. Remove `\"use strict\"`." Fix: delete the statement and its line. Safe: yes.

TypeScript: `"use strict"`

Canoa: the line is removed

### `ts-process`

- `process.env.X`, `process.env["X"]`, `process.argv`: "Read the environment with `env.get(\"<X>\")` from `std:env`, and the arguments with `process.args()` from `std:process`." Fix: `process.env.<X>` and `process.env["<X>"]`: write `env.get("<X>")`, with the import; `process.argv`: write `process.args()`, with the import. Safe: yes for `env`; no for `argv`.

TypeScript: `const port = process.env.PORT ?? "8080"`

Canoa: `const port = env.get("PORT") ?? "8080"`, and `import * as env from "std:env"`

### `ts-timers`

- `setTimeout(f, ms)`, `setInterval(f, ms)`, `clearTimeout(t)`, `clearInterval(t)`: "Wait with `await time.sleep(ms)` from `std:time`, and run work beside the caller with `spawn`."

TypeScript: `setTimeout(() => print("late"), 100)`

Canoa: by hand: `spawn later()`, with `async fn later() { await time.sleep(100); print("late") }`

### `ts-fetch`

- `fetch(url)`, `fetch(url, options)`: "A request is `await http.fetch({ url: <url> })` from `std:http`, and gives a `Result`." Fix: for one argument: write `http.fetch({ url: <url> })`, with the import. Safe: no.

TypeScript: `const res = await fetch("/api/users")`

Canoa: `const res = await http.fetch({ url: "/api/users" })`, and `import * as http from "std:http"`

### `ts-date`

- `Date.now()`; `new Date(...)`, `Date.parse(s)`: "The clock is `time.now()` from `std:time`, in milliseconds. Canoa 0.1 has no dates." Fix: for `Date.now()`: write `time.now()`, with the import. Safe: yes for `Date.now()`.

TypeScript: `const start = Date.now()`

Canoa: `const start = time.now()`, and `import * as time from "std:time"`

### `ts-dom-global`

- `document`, `window`, `navigator`, `location`, `localStorage`, `sessionStorage`, `globalThis`, `alert`, `requestAnimationFrame`, `performance`: "`<name>` is a TypeScript global. Import it on a TypeScript target: `import { <name> } from \"ts:global\"`." Fix: insert `import { <name> } from "ts:global"` with the imports. Safe: no.

TypeScript: `document.title = "Todos"`

Canoa: `document.title = "Todos"`, and `import { document } from "ts:global"`
