# 4. Text

A `string` is a sequence of Unicode characters that never changes. A `char` is one of
those characters. This chapter covers how to build text, look inside it, cut it and
format it.

## Contents

- [Strings and characters](#strings-and-characters)
- [Templates](#templates)
- [Length and positions](#length-and-positions)
- [Search](#search)
- [Cut](#cut)
- [Split and join](#split-and-join)
- [Trim, pad, repeat and replace](#trim-pad-repeat-and-replace)
- [Characters](#characters)
- [Build a long text](#build-a-long-text)
- [How values print](#how-values-print)
- [Text and bytes](#text-and-bytes)
- [Reference](#reference)
- [Exercises](#exercises)

## Strings and characters

Double quotes make a `string`. Single quotes make a `char`, and hold exactly one
character. Backticks make a template.

<!-- test: run -->
```canoa
export fn main() {
  const name = "Canoa"
  const first = 'C'
  print(name)
  print(first)
  print("a \"quoted\" word, a tab\tand a backslash \\")
  print("line one\nline two")
  print("\u{1F6F6} is a canoe")
}
```

```text
Canoa
C
a "quoted" word, a tab	and a backslash \
line one
line two
🛶 is a canoe
```

Coming from TypeScript, watch the single quotes: `'text'` is an error, with a fix that
writes the double quotes.

<!-- test: error CN1501 -->
```canoa
export fn main() {
  print('text')
}
```

`+` joins two strings, and only two strings. Put other values in a template.

## Templates

Between backticks, `${...}` holds any expression. A template can span several lines.

<!-- test: run -->
```canoa
type Item = { name: string, price: float, count: int }

fn receipt(item: Item): string {
  const total = item.price * item.count
  return `item:  ${item.name}
count: ${item.count}
total: ${total.toFixed(2)}`
}

export fn main() {
  print(receipt({ name: "paddle", price: 24.5, count: 2 }))
  print(`${1 + 1} is ${1 + 1 == 2 ? "two" : "not two"}`)
}
```

```text
item:  paddle
count: 2
total: 49.00
2 is two
```

The text between the backticks is taken as it is, with its line ends and its spaces.

## Length and positions

`count()` gives the number of characters. A position is a count of characters from the
start, beginning at 0.

<!-- test: run -->
```canoa
export fn main() {
  const word = "maçã"
  print(word.count())
  print(word.at(0))
  print(word.at(2))
  print(word.at(9))
  print(word.at(0) ?? '?')
  print("".isEmpty)
  print("🛶🌊".count())
}
```

```text
4
m
ç
null
m
true
2
```

- `s.at(i)` gives `char?`. It is `null` when there is no such position.
- `isEmpty` is read with no parentheses, like `length` on an array.
- There is no `s.length` and no `s[i]`. Counting and indexing walk the text from its
  start, so they are calls and not fields. For repeated access by position, take
  `s.chars()` once.

A character is a **Unicode scalar value**. An accent may be its own scalar: `"é"` can be one
character or two, `e` and a combining accent. Two such strings are not equal.

## Search

A search that may find nothing returns an optional, not `-1`.

<!-- test: run -->
```canoa
export fn main() {
  const path = "src/pages/home.cn"
  print(path.includes("pages"))
  print(path.startsWith("src/"))
  print(path.endsWith(".ts"))
  print(path.indexOf("/"))
  print(path.lastIndexOf("/"))
  print(path.indexOf("?"))
  const at = path.indexOf("home") ?? return
  print(`home starts at ${at}`)
}
```

```text
true
true
false
3
9
null
home starts at 10
```

Counting how often a text appears:

<!-- test: run -->
```canoa
fn occurrences(text: string, part: string): int {
  return text.split(part).length - 1
}

export fn main() {
  print(occurrences("banana", "an"))
  print(occurrences("banana", "x"))
}
```

```text
2
0
```

## Cut

`slice(start, end)` takes a part by position; `end` is not included. A negative position
counts from the end. A position outside the text is moved to the nearest end, never a trap.

<!-- test: run -->
```canoa
export fn main() {
  const word = "paddling"
  print(word.slice(0, 6))
  print(word.slice(3))
  print(word.slice(-3))
  print(word.slice(0, -3))
  print(word.slice(4, 100))
}
```

```text
paddli
dling
ing
paddl
ling
```

Most of the time you want to cut at a text and not at a number. These functions do it, and
give `null` when the text is not there:

<!-- test: run -->
```canoa
export fn main() {
  const url = "https://example.com/docs/intro.html"
  print(url.before("://"))
  print(url.after("://"))
  print(url.afterLast("/"))
  print(url.beforeLast("/"))
  print(url.stripPrefix("https://"))
  print(url.stripSuffix(".md"))
  print(url.afterLast(".") ?? "no extension")
}
```

```text
https
example.com/docs/intro.html
intro.html
https://example.com/docs
example.com/docs/intro.html
null
html
```

They combine well with `??`:

<!-- test: run -->
```canoa
type Url = { scheme: string, host: string, path: string, query: string }

fn parseUrl(text: string): Url? {
  const [scheme, rest] = text.splitOnce("://") ?? return null
  const beforeQuery = rest.before("?") ?? rest
  return {
    scheme,
    host: beforeQuery.before("/") ?? beforeQuery,
    path: `/${beforeQuery.after("/") ?? ""}`,
    query: rest.after("?") ?? "",
  }
}

export fn main() {
  print(parseUrl("https://example.com/docs/intro?lang=en"))
  print(parseUrl("http://localhost"))
  print(parseUrl("not a url"))
}
```

```text
{ scheme: "https", host: "example.com", path: "/docs/intro", query: "lang=en" }
{ scheme: "http", host: "localhost", path: "/", query: "" }
null
```

## Split and join

<!-- test: run -->
```canoa
export fn main() {
  print("a,b,,c".split(","))
  print("one two".split(" "))
  print("key=value=more".splitOnce("="))
  print("first\nsecond\r\nthird".lines())
  print(["a", "b", "c"].join("-"))
  print([1, 2, 3].join(" + "))
}
```

```text
["a", "b", "", "c"]
["one", "two"]
["key", "value=more"]
["first", "second", "third"]
a-b-c
1 + 2 + 3
```

- `split` keeps empty parts. Remove them with `.filter((part) => !part.isEmpty)`.
- `splitOnce` gives a pair, or `null`. It is the right tool for `key=value`.
- `lines` accepts `\n` and `\r\n`.
- For a list of characters write `s.chars()`; `s.split("")` is an error that says so.

Splitting into words, where several spaces may stand together:

<!-- test: run -->
```canoa
fn words(text: string): string[] {
  return text.split(" ").filter((word) => !word.isEmpty)
}

fn titleCase(text: string): string {
  return words(text)
    .map((word) => `${word.slice(0, 1).toUpperCase()}${word.slice(1).toLowerCase()}`)
    .join(" ")
}

export fn main() {
  print(words("  the   quick brown  fox "))
  print(titleCase("the QUICK brown fox"))
}
```

```text
["the", "quick", "brown", "fox"]
The Quick Brown Fox
```

## Trim, pad, repeat and replace

<!-- test: run -->
```canoa
export fn main() {
  print(`[${"  text ".trim()}]`)
  print(`[${"  text ".trimStart()}]`)
  print(`[${"  text ".trimEnd()}]`)
  print("7".padStart(3, "0"))
  print("name".padEnd(8, ".") + "Ana")
  print("=".repeat(12))
  print("a-b-c".replaceAll("-", "/"))
  print("Straße".toUpperCase())
  print("CANOA".toLowerCase())
}
```

```text
[text]
[text ]
[  text]
007
name....Ana
============
a/b/c
STRASSE
canoa
```

There is no `replace` that changes only the first match, and there are no regular
expressions in 0.1. A first match is one line:

<!-- test: run -->
```canoa
fn replaceFirst(text: string, search: string, replacement: string): string {
  const [before, after] = text.splitOnce(search) ?? return text
  return `${before}${replacement}${after}`
}

export fn main() {
  print(replaceFirst("one fish, two fish", "fish", "canoe"))
}
```

```text
one canoe, two fish
```

A table with aligned columns:

<!-- test: run -->
```canoa
type Row = { item: string, price: float }

export fn main() {
  const rows: Row[] = [{ item: "paddle", price: 24.5 }, { item: "life vest", price: 119 }]
  print(`${"item".padEnd(12)}${"price".padStart(8)}`)
  print("-".repeat(20))
  for (const row of rows) {
    print(`${row.item.padEnd(12)}${row.price.toFixed(2).padStart(8)}`)
  }
}
```

```text
item           price
--------------------
paddle         24.50
life vest     119.00
```

## Characters

A `for` loop over a string gives its characters. `char` has an order and a numeric code.

<!-- test: run -->
```canoa
fn isDigit(c: char): bool {
  return c >= '0' && c <= '9'
}

fn isLetter(c: char): bool {
  return c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z'
}

export fn main() {
  let letters = 0
  let digits = 0
  for (const c of "Room 101, floor 2") {
    if (isLetter(c)) {
      letters++
    } else if (isDigit(c)) {
      digits++
    }
  }
  print(`${letters} letters, ${digits} digits`)
  print('A'.code)
  print(char('A'.code + 1))
  print('7'.code - '0'.code)
}
```

```text
9 letters, 4 digits
65
B
7
```

`char(code)` traps with `invalid char` when the code is not a Unicode scalar value.

A Caesar cipher uses all of it:

<!-- test: run -->
```canoa
fn shift(c: char, by: int): char {
  if (c < 'a' || c > 'z') {
    return c
  }
  const place = (c.code - 'a'.code + by + 26) % 26
  return char('a'.code + place)
}

fn caesar(text: string, by: int): string {
  return text.chars().map((c) => string(shift(c, by))).join("")
}

export fn main() {
  const secret = caesar("meet at the river", 3)
  print(secret)
  print(caesar(secret, -3))
}
```

```text
phhw dw wkh ulyhu
meet at the river
```

## Build a long text

`+=` in a loop is fine for a short text. For a long one, use a `TextWriter`. It grows in
place on each target.

<!-- test: run -->
```canoa
fn list(items: string[]): string {
  let out = TextWriter()
  out.write("<ul>\n")
  for (const item of items) {
    out.write(`  <li>${item}</li>\n`)
  }
  out.write("</ul>")
  return out.toString()
}

export fn main() {
  print(list(["bow", "stern"]))
}
```

```text
<ul>
  <li>bow</li>
  <li>stern</li>
</ul>
```

When you already have an array of parts, `parts.join("\n")` is simpler.

To put text from a user inside HTML, escape it with `html.escape` of
[`std:html`](17-standard-library.md#html).

## How values print

`print`, `string(x)` and a template give the same text for a value. Inside an array, a
record or a map, a string has quotes, so that `["a, b"]` and `["a", "b"]` look different.

<!-- test: run -->
```canoa
type Point = { x: int, y: int, label?: string }

enum Shape { Circle(radius: float), Empty }

export fn main() {
  print("text")
  print(["text", "more"])
  const p: Point = { x: 1, y: 2 }
  print(p)
  const shapes: Shape[] = [.Circle(1.5), .Empty]
  print(shapes)
  print(Map([["a", 1]]))
  print(Set([1, 2]))
  const pair: [string, float] = ["pi", 3.14]
  print(pair)
  print(string([1, 2]).count())
}
```

```text
text
["text", "more"]
{ x: 1, y: 2, label: null }
[Circle(1.5), Empty]
Map { "a": 1 }
Set [1, 2]
["pi", 3.14]
6
```

The same text comes out on each of the four targets.

## Text and bytes

`bytes()` gives the UTF-8 bytes of a text. `string.fromUtf8` goes back, and gives `null`
when the bytes are not valid UTF-8.

<!-- test: run -->
```canoa
export fn main() {
  const bytes = "maçã".bytes()
  print(bytes.length)
  print(bytes.toArray())
  print(string.fromUtf8(bytes))
  print(string.fromUtf8(Bytes.from([u8(0xFF)])))
}
```

```text
6
[109, 97, 195, 167, 195, 163]
maçã
null
```

## Reference

| Call | Result |
| --- | --- |
| `s.count()`, `s.isEmpty` | the number of characters, whether it is 0 |
| `s.at(i)` | `char?` |
| `s.chars()`, `s.bytes()` | `char[]`, `Bytes` |
| `s.slice(start = 0, end?)` | a part by position |
| `s.indexOf(t)`, `s.lastIndexOf(t)` | `int?` |
| `s.includes(t)`, `s.startsWith(t)`, `s.endsWith(t)` | `bool` |
| `s.before(t)`, `s.after(t)`, `s.beforeLast(t)`, `s.afterLast(t)` | `string?` |
| `s.stripPrefix(t)`, `s.stripSuffix(t)` | `string?` |
| `s.split(t)`, `s.lines()` | `string[]` |
| `s.splitOnce(t)` | `[string, string]?` |
| `s.trim()`, `s.trimStart()`, `s.trimEnd()` | without spaces at the ends |
| `s.padStart(n, fill = " ")`, `s.padEnd(n, fill = " ")` | at least `n` characters |
| `s.repeat(n)`, `s.replaceAll(a, b)` | `string` |
| `s.toUpperCase()`, `s.toLowerCase()` | `string` |
| `string(x)` | the text of any value with `Display` |
| `string.fromUtf8(bytes)` | `string?` |
| `c.code`, `char(code)` | the number of a character, and back |
| `TextWriter()`, `w.write(t)`, `w.toString()` | a text that grows |

## Exercises

1. Write `isPalindrome(text: string): bool` that ignores case and everything that is not a
   letter.
2. Write `slug(title: string): string` that turns `Hello, big World!` into
   `hello-big-world`.
3. Write `mask(card: string): string` that shows only the last four characters.

<details>
<summary>Answers</summary>

<!-- test: run -->
```canoa
fn isWordChar(c: char): bool {
  return c >= 'a' && c <= 'z' || c >= '0' && c <= '9'
}

fn isPalindrome(text: string): bool {
  const letters = text.toLowerCase().chars().filter((c) => isWordChar(c))
  return letters == letters.toReversed()
}

fn slug(title: string): string {
  const plain = title.toLowerCase().chars().map((c) => isWordChar(c) ? string(c) : " ")
  return plain.join("").split(" ").filter((part) => !part.isEmpty).join("-")
}

fn mask(card: string): string {
  return card.slice(-4).padStart(card.count(), "*")
}

export fn main() {
  print(isPalindrome("Never odd or even"))
  print(slug("Hello, big World!"))
  print(mask("1234567812345678"))
}
```

```text
true
hello-big-world
************5678
```

</details>

---

[Previous: Numbers](03-numbers.md) · [Contents](README.md) · [Next: Control flow](05-control-flow.md)
