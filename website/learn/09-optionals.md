# 9. Optionals

A value that may be absent has a type that says so. `string?` holds a string or `null`;
`string` always holds a string. The compiler makes you handle the `null` before you use the
value, so "cannot read property of undefined" does not happen.

## Contents

- [A type with a question mark](#a-type-with-a-question-mark)
- [A default with ??](#a-default-with-)
- [Test for null](#test-for-null)
- [Leave early](#leave-early)
- [Reach through with ?.](#reach-through-with-)
- [Assert with !](#assert-with-)
- [Assign when empty](#assign-when-empty)
- [Optional fields and parameters](#optional-fields-and-parameters)
- [Optionals in match](#optionals-in-match)
- [What narrows, and what does not](#what-narrows-and-what-does-not)
- [Lists of optionals](#lists-of-optionals)
- [Null, empty and missing](#null-empty-and-missing)
- [Which form to choose](#which-form-to-choose)
- [Exercises](#exercises)

## A type with a question mark

<!-- test: run -->
```canoa
fn half(n: int): int? {
  return n % 2 == 0 ? n.div(2) : null
}

export fn main() {
  print(half(10))
  print(half(7))
  const name: string? = null
  print(name)
}
```

```text
5
null
null
```

`null` is the only empty value. There is no `undefined`.

An `int?` is not an `int`. Using it as one is an error, and the message says what to do:

<!-- test: error CN2316 -->
```canoa
fn half(n: int): int? {
  return n % 2 == 0 ? n.div(2) : null
}

export fn main() {
  print(half(10) + 1)
}
```

Many functions of the library return an optional, because the answer may not exist:

| Call | `null` when |
| --- | --- |
| `xs.at(i)`, `xs.first()`, `xs.last()` | the position does not exist |
| `xs.find(f)`, `xs.findIndex(f)`, `xs.indexOf(x)` | nothing matches |
| `xs.min()`, `xs.max()`, `xs.pop()` | the array is empty |
| `m.get(key)` | the key is absent |
| `int.parse(text)`, `float.parse(text)` | the text is not a number |
| `text.before(mark)`, `text.after(mark)` | the mark is absent |

## A default with ??

`a ?? b` is `a`, or `b` when `a` is `null`. The right side runs only when it is needed.

<!-- test: run -->
```canoa
fn slow(): int {
  print("computing")
  return 8080
}

export fn main() {
  const port = int.parse("3000") ?? slow()
  print(port)
  const other = int.parse("x") ?? slow()
  print(other)
  const ages = Map([["Ana", 31], ["Bob", 27]])
  print(ages.get("Eva") ?? ages.get("Bob") ?? 0)
}
```

```text
3000
computing
8080
27
```

`??` looks at `null` only. `0`, `false` and `""` are values, so they stay.

## Test for null

After a test, the compiler knows more about the variable. This is called **narrowing**:
inside the `if`, `email` is a `string`.

<!-- test: run -->
```canoa
type User = { name: string, email?: string }

fn contact(user: User): string {
  if (user.email != null) {
    return user.email.toLowerCase()
  }
  return `${user.name} has no email`
}

export fn main() {
  print(contact({ name: "Ana", email: "ANA@example.com" }))
  print(contact({ name: "Bob" }))
}
```

```text
ana@example.com
Bob has no email
```

It also works with `==`, `&&`, `||`, `? :` and after an `if` that leaves:

<!-- test: run -->
```canoa
fn size(text: string?): int {
  if (text == null || text.isEmpty) {
    return 0
  }
  return text.count()
}

fn initial(name: string?): string {
  return name != null && !name.isEmpty ? name.slice(0, 1) : "?"
}

export fn main() {
  print([size(null), size(""), size("abc")])
  print(initial("Bia") + initial(null))
}
```

```text
[0, 0, 3]
B?
```

A condition is always a `bool`. `if (name)` is an error, because "is it null?" and "is it
empty?" are two questions:

<!-- test: error CN2325 -->
```canoa
export fn show(name: string?) {
  if (name) {
    print(name)
  }
}
```

## Leave early

The right side of `??` may leave the function or the loop. This is the most useful form of
all, because the rest of the code then works with a plain value.

<!-- test: run -->
```canoa
fn domain(address: string): string? {
  const host = address.after("@") ?? return null
  return host.before(".")
}

fn total(texts: string[]): int {
  let sum = 0
  for (const text of texts) {
    const n = int.parse(text) ?? continue
    sum += n
  }
  return sum
}

export fn main() {
  print(domain("ana@example.com"))
  print(domain("nothing here"))
  print(total(["1", "two", "3"]))
}
```

```text
example
null
4
```

The possible exits are `?? return`, `?? return value`, `?? break`, `?? continue` and
`?? trap("message")`.

## Reach through with ?.

`a?.b` is `null` when `a` is `null`, and `a.b` otherwise. The rest of the chain is skipped
too, so one `?.` is enough for `a?.b.c`.

<!-- test: run -->
```canoa
type Address = { city: string, zip?: string }

type Customer = { name: string, address?: Address }

fn label(customer: Customer): string {
  const zip = customer.address?.zip?.replaceAll("-", "") ?? "no zip"
  return `${customer.address?.city.toUpperCase() ?? "unknown city"}, ${zip}`
}

export fn main() {
  print(label({ name: "Ana", address: { city: "Natal", zip: "59000-000" } }))
  print(label({ name: "Bob", address: { city: "Recife" } }))
  print(label({ name: "Eva" }))
}
```

```text
NATAL, 59000000
RECIFE, no zip
unknown city, no zip
```

An assignment through `?.` is an error, because it could silently do nothing. Write the
`if`, or use `!`.

## Assert with !

`x!` is the value of `x`, and a trap when it is `null`. A trap ends the program: use `!` only
where a `null` would be a bug in your code, never for input.

<!-- test: run -->
```canoa
export fn main() {
  const names = ["Ana", "Bob"]
  print(names.first()!.toUpperCase())
  let stock = Map([["rope", 2], ["paddle", 4]])
  stock.get("rope")! += 1
  print(stock.get("rope")!)
}
```

```text
ANA
3
```

<!-- test: run 70 -->
```canoa
export fn main() {
  const names: string[] = []
  print("before")
  print(names.first()!)
}
```

```text
before
```

The program stops with the line `canoa: trap: null value` and exit status 70. When a reader
needs a better message, write `?? trap("the list of names is never empty here")`.

## Assign when empty

`x ??= value` assigns only when `x` is `null`:

<!-- test: run -->
```canoa
type Config = { title?: string, width?: int }

export fn main() {
  let config: Config = { width: 320 }
  config.title ??= "Untitled"
  config.width ??= 800
  print(config)
}
```

```text
{ title: "Untitled", width: 320 }
```

## Optional fields and parameters

`name?: T` in a record or a parameter list means `name: T? = null`: the type is optional,
and it may be left out.

<!-- test: run -->
```canoa
type Song = { title: string, artist: string, year?: int }

fn play(song: Song, volume?: int): string {
  const year = song.year != null ? ` (${song.year})` : ""
  return `${song.title}${year} at ${volume ?? 50}%`
}

export fn main() {
  print(play({ title: "Mar", artist: "Ana" }))
  print(play({ title: "Rio", artist: "Ana", year: 1999 }, 80))
}
```

```text
Mar at 50%
Rio (1999) at 80%
```

When a function always uses the same default, write the default in the signature:
`volume: int = 50`. Use `volume?: int` when "not given" means something on its own.

## Optionals in match

`null` is a pattern, and a name takes the value:

<!-- test: run -->
```canoa
enum Level { Low, High }

fn describe(level: Level?): string {
  return match (level) {
    null => "not set",
    .Low => "low",
    .High => "high",
  }
}

fn show(score: int?): string {
  return match (score) {
    null => "-",
    0 => "none",
    _ if (score < 0) => `minus ${-score}`,
    _ => string(score),
  }
}

export fn main() {
  print([describe(null), describe(.High)])
  print([show(null), show(0), show(-3), show(12)])
}
```

```text
["not set", "high"]
["-", "none", "minus 3", "12"]
```

- A variant pattern goes straight through the optional: you write `.Low`, not "some of
  `.Low`".
- In the arms below `null`, the matched variable is narrowed: `score` is an `int` there. Use
  `_` and the name of the variable, because a new name in the pattern would have the type
  `int?` again.

## What narrows, and what does not

A test narrows a **name** or a **path of fields** from a name, such as `user.address.zip`. It
does not narrow a call or an index, because the next call may give something else. Put the
value in a `const` first:

<!-- test: run -->
```canoa
export fn main() {
  const ages = Map([["Ana", 31]])
  const age = ages.get("Ana")
  if (age != null) {
    print(age + 1)
  }
  const texts: string?[] = [null, "b"]
  for (const text of texts) {
    if (text != null) {
      print(text.toUpperCase())
    }
  }
}
```

```text
32
B
```

Writing to the variable ends the narrowing, and the compiler starts again from the type of
the new value:

<!-- test: run -->
```canoa
type Node = { value: int, next?: Node }

fn sum(list: Node?): int {
  let total = 0
  let node = list
  while (node != null) {
    total += node.value
    node = node.next
  }
  return total
}

export fn main() {
  print(sum({ value: 1, next: { value: 2, next: { value: 3 } } }))
}
```

```text
6
```

A top-level `let` can change during any call. Read it into a local first:

<!-- test: run -->
```canoa
type User = { name: string }

let current: User? = null

fn greet(): string {
  const user = current ?? return "please sign in"
  return `welcome, ${user.name}`
}

export fn main() {
  print(greet())
  current = { name: "Ana" }
  print(greet())
}
```

```text
please sign in
welcome, Ana
```

## Lists of optionals

`int?[]` is a list whose elements may be `null`. `int[]?` is a list that may be absent. To
drop the empty elements, use `flatMap` or a loop with `?? continue`:

<!-- test: run -->
```canoa
fn numbers(texts: string[]): int[] {
  return texts.flatMap((text) => {
    const n = int.parse(text) ?? return []
    return [n]
  })
}

fn all(texts: string[]): int[]? {
  let out: int[] = []
  for (const text of texts) {
    out.push(int.parse(text) ?? return null)
  }
  return out
}

export fn main() {
  print(numbers(["1", "x", "3"]))
  print(all(["1", "x", "3"]))
  print(all(["1", "2", "3"]))
  const seats: int?[] = [4, null, 2]
  print(seats.reduce((sum, n) => sum + (n ?? 0), 0))
}
```

```text
[1, 3]
null
[1, 2, 3]
6
```

`numbers` keeps what works. `all` gives a result only when everything works.

## Null, empty and missing

An optional of an optional does not exist: `int??` is an error. When you need three states,
such as "not loaded", "loaded, and there is none" and "loaded, here it is", use an enum:

<!-- test: run -->
```canoa
enum Photo { Unknown, None, Url(text: string) }

fn tag(photo: Photo): string {
  return match (photo) {
    .Unknown => "loading",
    .None => "no photo",
    .Url(text) => `photo at ${text}`,
  }
}

export fn main() {
  print([tag(.Unknown), tag(.None), tag(.Url("/a.png"))])
}
```

```text
["loading", "no photo", "photo at /a.png"]
```

In JSON, a missing key and a `null` both become `null` in the record
([chapter 16](16-json.md)).

## Which form to choose

| You want | Write |
| --- | --- |
| a default | `x ?? value` |
| to stop when it is absent | `const y = x ?? return` |
| to skip this round of a loop | `const y = x ?? continue` |
| one field of it, or `null` | `x?.field` |
| two different paths | `if (x != null) { ... } else { ... }` |
| to handle each case of an optional enum | `match (x) { null => ..., ... }` |
| to state that `null` is a bug | `x!`, or `x ?? trap("why")` |
| to tell the caller why it failed | a `Result`, [chapter 13](13-errors.md) |

## Exercises

1. Write `firstWord(text: string): string?` that gives the first word, or `null` for blank
   text.
2. Write `parsePoint(text: string): Point?` that reads `"3,4"`.
3. Given `type Person = { name: string, boss?: Person }`, write `top(person: Person): string`
   that gives the name of the person at the top of the chain.

<details>
<summary>Answers</summary>

<!-- test: run -->
```canoa
type Point = { x: int, y: int }

type Person = { name: string, boss?: Person }

fn firstWord(text: string): string? {
  return text.trim().split(" ").find((word) => !word.isEmpty)
}

fn parsePoint(text: string): Point? {
  const x = int.parse(text.before(",") ?? return null) ?? return null
  const y = int.parse(text.after(",") ?? return null) ?? return null
  return { x, y }
}

fn top(person: Person): string {
  const boss = person.boss ?? return person.name
  return top(boss)
}

export fn main() {
  print([firstWord("  hello world "), firstWord("   ")])
  print([parsePoint("3,4"), parsePoint("3;4"), parsePoint("3,y")])
  print(top({ name: "Ana", boss: { name: "Bob", boss: { name: "Eva" } } }))
}
```

```text
["hello", null]
[{ x: 3, y: 4 }, null, null]
Eva
```

</details>

---

[Previous: Enums and match](08-enums-and-match.md) · [Contents](README.md) · [Next: Arrays](10-arrays.md)
