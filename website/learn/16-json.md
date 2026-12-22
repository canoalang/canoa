# 16. JSON

`std:json` turns a Canoa value into JSON text and back. The type is the schema: the compiler
writes the reader and the writer for it, so there is no separate schema library, no
decorator and no reflection at run time.

## Contents

- [Write and read](#write-and-read)
- [Decoding is checked](#decoding-is-checked)
- [The error](#the-error)
- [Optional fields and defaults](#optional-fields-and-defaults)
- [Unknown fields](#unknown-fields)
- [Enums](#enums)
- [Maps, sets and tuples](#maps-sets-and-tuples)
- [Numbers](#numbers)
- [Other names on the wire](#other-names-on-the-wire)
- [Rules that a type cannot say](#rules-that-a-type-cannot-say)
- [JSON of unknown shape](#json-of-unknown-shape)
- [Generic functions](#generic-functions)
- [Change a format without breaking it](#change-a-format-without-breaking-it)
- [Reference](#reference)
- [Exercises](#exercises)

## Write and read

<!-- test: run -->
```canoa
import * as json from "std:json"

type Todo = { id: int, title: string, done: bool }

export fn main() {
  const text = json.encode<Todo[]>([{ id: 1, title: "pack", done: false }])
  print(text)
  print(json.decode<Todo[]>(text))
}
```

```text
[{"id":1,"title":"pack","done":false}]
Ok([{ id: 1, title: "pack", done: false }])
```

- `encode` never fails. The text has no extra spaces, and the fields are in the order of the
  type. All four targets write the same bytes.
- `decode<T>(text)` returns a `Result<T, json.JsonError>`.
- Import `std:json` with a prefix. There is no global `JSON` object.

## Decoding is checked

In TypeScript, `JSON.parse(text) as User` is a promise that nobody checks. In Canoa, a value
of type `User` really has the shape of `User`:

<!-- test: run -->
```canoa
import * as json from "std:json"

type User = { name: string, age: int }

fn read(text: string): string {
  return match (json.decode<User>(text)) {
    .Ok(user) => `${user.name}, ${user.age}`,
    .Err(error) => `${error.path}: ${error.message}`,
  }
}

export fn main() {
  print(read(`{"name": "Ana", "age": 31}`))
  print(read(`{"name": "Ana"}`))
  print(read(`{"name": "Ana", "age": "31"}`))
  print(read(`{"name": "Ana", "age": 31.5}`))
  print(read(`["Ana", 31]`))
  print(read(`{"name": "Ana", "age": 31,}`))
}
```

```text
Ana, 31
$.age: missing field
$.age: expected a number, found a string
$.age: not a whole number
$: expected an object, found an array
$: invalid JSON
```

## The error

`JsonError` has a `message` and a `path`. The path starts at `$` and leads to the wrong
value, also deep inside a large document:

<!-- test: run -->
```canoa
import * as json from "std:json"

type Address = { city: string, zip: string }

type Customer = { name: string, addresses: Address[], limits: Map<string, int> }

fn problem(text: string): string {
  return match (json.decode<Customer[]>(text)) {
    .Ok(_) => "no problem",
    .Err(error) => `${error.path}: ${error.message}`,
  }
}

export fn main() {
  const address = `{"city": "Rio", "zip": 20000}`
  print(problem(`[{"name": "Ana", "addresses": [${address}], "limits": {}}]`))
  print(problem(`[{"name": "Ana", "addresses": [], "limits": {"day": "ten"}}]`))
  print(problem(`[{"name": "Ana", "addresses": [], "limits": {"day": 10}}]`))
}
```

```text
$[0].addresses[0].zip: expected a string, found a number
$[0].limits["day"]: expected a number, found a string
no problem
```

When a program decodes several documents, say which one was wrong. `try` in a function with
the error type `Error` also accepts a `JsonError`; `mapErr` writes your own message:

<!-- test: run -->
```canoa
import * as json from "std:json"

type Config = { port: int }

fn load(name: string, text: string): Result<Config, string> {
  return json.decode<Config>(text).mapErr((e) => `${name}, at ${e.path}: ${e.message}`)
}

export fn main() {
  print(load("dev.json", `{"port": 3000}`))
  print(load("live.json", `{"port": true}`))
}
```

```text
Ok({ port: 3000 })
Err("live.json, at $.port: expected a number, found a boolean")
```

## Optional fields and defaults

| Declaration | A missing key gives | Written when |
| --- | --- | --- |
| `name: string` | the error `missing field` | always |
| `note?: string` | `null` | the value is not `null` |
| `port: int = 80` | 80 | always |
| `tags: string[] = []` | `[]` | always |

<!-- test: run -->
```canoa
import * as json from "std:json"

type Server = { host: string, port: int = 80, note?: string, tags: string[] = [] }

export fn main() {
  print(json.decode<Server>(`{"host": "a"}`))
  print(json.decode<Server>(`{"host": "a", "note": null, "port": 443}`))
  print(json.encode<Server>({ host: "a" }))
  print(json.encode<Server>({ host: "a", note: "old", tags: ["x"] }))
}
```

```text
Ok({ host: "a", port: 80, note: null, tags: [] })
Ok({ host: "a", port: 443, note: null, tags: [] })
{"host":"a","port":80,"tags":[]}
{"host":"a","port":80,"note":"old","tags":["x"]}
```

For an optional field, a missing key and `null` in the text are the same. A field with a
default is different: `"port": null` is an error, because the type is `int`.

## Unknown fields

A key that the type does not have is skipped. So you declare only the fields that you use,
and a service can add new ones without breaking you:

<!-- test: run -->
```canoa
import * as json from "std:json"

type Repository = { name: string, stars: int }

export fn main() {
  const text = `{"id": 7, "name": "canoa", "stars": 12, "owner": {"login": "ana"}}`
  print(json.decode<Repository>(text))
}
```

```text
Ok({ name: "canoa", stars: 12 })
```

This also means that decoding and encoding again loses the unknown keys. Do not rewrite a
file that belongs to someone else this way, unless your type has all of its fields.

## Enums

<!-- test: run -->
```canoa
import * as json from "std:json"

enum Level { Low, High }

enum Status: string { Active = "active", Closed = "closed" }

enum Shape { Circle(radius: float), Rect(width: float, height: float), Empty }

type Item = { level: Level, status: Status, shape: Shape }

export fn main() {
  const items: Item[] = [
    { level: .Low, status: .Active, shape: .Circle(1.5) },
    { level: .High, status: .Closed, shape: .Empty },
  ]
  for (const item of items) {
    print(json.encode(item))
  }
  print(json.decode<Shape>(`{"kind": "Rect", "width": 3, "height": 4}`))
  print(json.decode<Shape>(`{"kind": "Star"}`))
  print(json.decode<Status>(`"open"`))
}
```

```text
{"level":"Low","status":"active","shape":{"kind":"Circle","radius":1.5}}
{"level":"High","status":"closed","shape":{"kind":"Empty"}}
Ok(Rect(3, 4))
Err({ message: "unknown variant \"Star\"", path: "$.kind" })
Err({ message: "unknown variant \"open\"", path: "$" })
```

| Enum | JSON |
| --- | --- |
| no payload | the name: `"Low"` |
| raw values | the raw value: `"active"` or `3` |
| at least one payload | an object with `kind` and the payload fields |

The last form is the tagged union that TypeScript programs use, so both sides can read it.

## Maps, sets and tuples

<!-- test: run -->
```canoa
import * as json from "std:json"

export fn main() {
  print(json.encode(Map([["b", 2], ["a", 1]])))
  print(json.encode(Map([[1, "one"], [2, "two"]])))
  print(json.encode(Set(["x", "y"])))
  const pair: [string, int] = ["Ana", 31]
  print(json.encode(pair))
  print(json.decode<Map<string, int>>(`{"b": 2, "a": 1}`))
  print(json.decode<[string, int]>(`["Ana"]`))
}
```

```text
{"b":2,"a":1}
[[1,"one"],[2,"two"]]
["x","y"]
["Ana",31]
Ok(Map { "b": 2, "a": 1 })
Err({ message: "expected 2 elements, found 1", path: "$" })
```

A `Map` with `string` keys is a JSON object. With another key type it is an array of pairs,
because a JSON object has only text keys.

## Numbers

<!-- test: run -->
```canoa
import * as json from "std:json"

type Row = { count: int, ratio: float, id: i64 }

export fn main() {
  print(json.encode<Row>({ count: 3, ratio: 2.0, id: 9007199254740993 }))
  print(json.decode<Row>(`{"count": 3.0, "ratio": 2, "id": "9007199254740993"}`))
  print(json.decode<u8>("300"))
  print(json.encode(0.0 / 0.0))
}
```

```text
{"count":3,"ratio":2,"id":"9007199254740993"}
Ok({ count: 3, ratio: 2, id: 9007199254740993 })
Err({ message: "out of range for u8", path: "$" })
null
```

- An `i64` or a `u64` travels as a string, because many JSON readers lose digits above 2^53.
- `NaN` and the infinities do not exist in JSON. They become `null`.
- A small type such as `u8` checks the range for you.

## Other names on the wire

The JSON key is the name of the field. When a service uses `user_name`, you have two
choices. A field may simply have that name:

<!-- test: run -->
```canoa
import * as json from "std:json"

type UserRow = { user_name: string, created_at: string }

type User = { name: string, created: string }

fn fromRow(row: UserRow): User {
  return { name: row.user_name, created: row.created_at }
}

export fn main() {
  const text = `[{"user_name": "Ana", "created_at": "2026-01-02"}]`
  print(json.decode<UserRow[]>(text).map((rows) => rows.map(fromRow)))
}
```

```text
Ok([{ name: "Ana", created: "2026-01-02" }])
```

Two types look like more work, but they pay off: `UserRow` follows the service and `User`
follows your program, and one function is the only place that knows both.

## Rules that a type cannot say

`age: int` accepts -5. Check such rules right after the decode, in one function, and return
the same kind of error:

<!-- test: run -->
```canoa
import * as json from "std:json"

type SignUp = { email: string, age: int }

fn readSignUp(text: string): Result<SignUp, string[]> {
  const form = match (json.decode<SignUp>(text)) {
    .Ok(form) => form,
    .Err(error) => {
      return .Err([`${error.path}: ${error.message}`])
    }
  }
  let problems: string[] = []
  if (!form.email.includes("@")) {
    problems.push("email: this is not an address")
  }
  if (form.age < 13 || form.age > 130) {
    problems.push(`age: ${form.age} is not between 13 and 130`)
  }
  return problems.length == 0 ? .Ok(form) : .Err(problems)
}

export fn main() {
  print(readSignUp(`{"email": "ana@example.com", "age": 31}`))
  print(readSignUp(`{"email": "ana", "age": 5}`))
  print(readSignUp(`{"email": "ana"}`))
}
```

```text
Ok({ email: "ana@example.com", age: 31 })
Err(["email: this is not an address", "age: 5 is not between 13 and 130"])
Err(["$.age: missing field"])
```

## JSON of unknown shape

`json.Value` holds any JSON. It is an ordinary enum, so `match` takes it apart:

<!-- test: run -->
```canoa
import * as json from "std:json"

fn describe(value: json.Value, depth: int = 0): string[] {
  const space = "  ".repeat(depth)
  return match (value) {
    .Null => [`${space}null`],
    .Bool(b) => [`${space}bool ${b}`],
    .Number(n) => [`${space}number ${n}`],
    .String(s) => [`${space}text ${s}`],
    .Array(items) =>
      [`${space}array of ${items.length}`, ...items.flatMap((item) => describe(item, depth + 1))],
    .Object(fields) =>
      fields
        .entries()
        .flatMap(([key, inner]) => [`${space}${key}:`, ...describe(inner, depth + 1)]),
  }
}

export fn main() {
  match (json.decode<json.Value>(`{"a": [1, "x", null], "b": {"c": true}}`)) {
    .Ok(value) => print(describe(value).join("\n")),
    .Err(error) => print(error.message),
  }
}
```

```text
a:
  array of 3
    number 1
    text x
    null
b:
  c:
    bool true
```

You can also build a `Value`, and you can use it for the one field whose shape varies:

<!-- test: run -->
```canoa
import * as json from "std:json"

type Event = { name: string, data: json.Value }

fn textOf(event: Event, key: string): string? {
  const fields = match (event.data) {
    .Object(fields) => fields,
    _ => {
      return null
    }
  }
  return match (fields.get(key)) {
    .String(text) => text,
    _ => null,
  }
}

export fn main() {
  match (json.decode<Event>(`{"name": "login", "data": {"user": "ana", "n": 2}}`)) {
    .Ok(event) => {
      print(textOf(event, "user"))
      print(textOf(event, "n"))
      print(json.encode(event))
    }
    .Err(error) => print(error.message),
  }
  const made: json.Value = .Object(Map([["ok", json.Value.Bool(true)]]))
  print(json.encode(made))
}
```

```text
ana
null
{"name":"login","data":{"user":"ana","n":2}}
{"ok":true}
```

Use `Value` at the edge only. A type of your own is shorter to use and is checked once.

## Generic functions

A function that works for every type with a JSON form asks for `T extends Json`:

<!-- test: run -->
```canoa
import * as json from "std:json"

type Page<T> = { items: T[], next?: int }

type User = { name: string }

fn decodePage<T extends Json>(text: string): Result<Page<T>, string> {
  return json.decode<Page<T>>(text).mapErr((e) => `bad page: ${e.path} ${e.message}`)
}

fn sameJson<T extends Json>(a: T, b: T): bool {
  return json.encode(a) == json.encode(b)
}

export fn main() {
  print(decodePage<User>(`{"items": [{"name": "Ana"}], "next": 2}`))
  print(decodePage<int>(`{"items": [1, 2, "x"]}`))
  print(sameJson([1, 2], [1, 2]))
}
```

```text
Ok({ items: [{ name: "Ana" }], next: 2 })
Err("bad page: $.items[2] expected a number, found a string")
true
```

Almost every type has a JSON form. Functions and tasks have none, and neither does a record
with such a field. The compiler says which part is the problem:

<!-- test: error CN2501 -->
```canoa
import * as json from "std:json"

type Button = { label: string, onClick: () => void }

export fn main() {
  const button: Button = { label: "ok", onClick: () => print("clicked") }
  print(json.encode(button))
}
```

## Change a format without breaking it

Stored files and other programs keep the old text. These changes are safe:

- add a field that is optional or has a default; old texts still decode;
- remove a field; the old key is then unknown and skipped;
- add a variant to an enum, when all readers are updated first.

These are not:

- rename a field or a variant, or change a type;
- add a field with no default;
- give the first payload to an enum that had none: every variant changes from `"Low"` to
  `{"kind":"Low"}`.

For those, keep a version in the document and convert:

<!-- test: run -->
```canoa
import * as json from "std:json"

type Version = { version: int = 1 }

type SettingsV1 = { theme: string }

type Settings = { version: int = 2, dark: bool, fontSize: int = 14 }

fn load(text: string): Result<Settings, json.JsonError> {
  const found = try json.decode<Version>(text)
  if (found.version == 1) {
    const old = try json.decode<SettingsV1>(text)
    return .Ok({ dark: old.theme == "dark" })
  }
  return json.decode<Settings>(text)
}

export fn main() {
  print(load(`{"theme": "dark"}`))
  print(load(`{"version": 2, "dark": false, "fontSize": 16}`))
}
```

```text
Ok({ version: 2, dark: true, fontSize: 14 })
Ok({ version: 2, dark: false, fontSize: 16 })
```

## Reference

| Canoa | JSON |
| --- | --- |
| `bool`, `string` | the same |
| `int`, small fixed-width types, `float` | number |
| `i64`, `u64` | string of digits |
| `char` | string of one character |
| `T?` | the value or `null`; left out as a field |
| record | object |
| enum | string, number, or object with `kind` |
| `T[]`, `Set<T>`, tuple | array |
| `Map<string, V>` | object |
| `Map<K, V>` | array of pairs |
| `Bytes` | Base64 string |
| `Result<T, E>` | `{"kind":"Ok","value":...}` or `{"kind":"Err","error":...}` |

| Call | Gives |
| --- | --- |
| `json.encode(value)` | `string` |
| `json.decode<T>(text)` | `Result<T, json.JsonError>` |
| `error.message`, `error.path` | what is wrong, and where |

## Exercises

1. Read `{"orders": [{"id": 1, "lines": [{"sku": "a", "count": 2}]}]}` into types of your own,
   and print the total count.
2. Write `fn pretty(value: json.Value): string` that writes JSON with two spaces of
   indentation.

<details>
<summary>Answers</summary>

<!-- test: run -->
```canoa
import * as json from "std:json"

type Line = { sku: string, count: int }

type Order = { id: int, lines: Line[] = [] }

type Orders = { orders: Order[] }

export fn main() {
  const text = `{"orders": [{"id": 1, "lines": [{"sku": "a", "count": 2}]}, {"id": 2}]}`
  match (json.decode<Orders>(text)) {
    .Ok(found) => {
      const lines = found.orders.flatMap((order) => order.lines)
      print(lines.reduce((sum, line) => sum + line.count, 0))
    }
    .Err(error) => print(`${error.path}: ${error.message}`),
  }
}
```

```text
2
```

<!-- test: run -->
```canoa
import * as json from "std:json"

fn block(open: string, close: string, parts: string[], indent: string): string {
  if (parts.length == 0) {
    return open + close
  }
  const inner = parts.map((part) => `${indent}  ${part}`).join(",\n")
  return `${open}\n${inner}\n${indent}${close}`
}

fn pretty(value: json.Value, indent: string = ""): string {
  const deeper = indent + "  "
  return match (value) {
    .Array(items) => block("[", "]", items.map((item) => pretty(item, deeper)), indent),
    .Object(fields) =>
      block(
        "{",
        "}",
        fields.entries().map(([key, inner]) => `${json.encode(key)}: ${pretty(inner, deeper)}`),
        indent,
      ),
    _ => json.encode(value),
  }
}

export fn main() {
  match (json.decode<json.Value>(`{"name":"Ana","tags":["a","b"],"extra":{}}`)) {
    .Ok(value) => print(pretty(value)),
    .Err(error) => print(error.message),
  }
}
```

```text
{
  "name": "Ana",
  "tags": [
    "a",
    "b"
  ],
  "extra": {}
}
```

</details>

---

[Previous: Testing](15-testing.md) · [Contents](README.md) · [Next: The standard library](17-standard-library.md)
