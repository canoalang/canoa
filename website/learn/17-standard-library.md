# 17. The standard library

Canoa has two layers of library:

- the **prelude**: `print`, `Math`, the methods of text, arrays, maps and sets. It is there
  without an import, and chapters 3 to 13 teach it;
- the **`std:` modules**: JSON, time, the environment, the process, HTML and HTTP. Each needs
  an import with a prefix.

Both do the same on every target, down to the text of an error.

## Contents

- [The modules](#the-modules)
- [Time](#time)
- [Arguments and exit status](#arguments-and-exit-status)
- [Environment variables](#environment-variables)
- [HTML](#html)
- [TextWriter](#textwriter)
- [What a target does not have](#what-a-target-does-not-have)
- [What is not in the library](#what-is-not-in-the-library)
- [Small functions to copy](#small-functions-to-copy)
- [The prelude on one page](#the-prelude-on-one-page)
- [Exercises](#exercises)

## The modules

| Module | Names | Where |
| --- | --- | --- |
| `std:json` | `encode`, `decode`, `Value`, `JsonError` | every target; [chapter 16](16-json.md) |
| `std:time` | `now`, `monotonic`, `sleep` | every target |
| `std:html` | `escape` | every target |
| `std:env` | `get` | every target, but not in a browser |
| `std:process` | `args`, `exit` | every target, but not in a browser |
| `std:http` | `fetch`, `serve`, `Request`, `Response`, ... | [chapter 27](27-http.md) |

The import is always `import * as name from "std:name"`:

<!-- test: error CN2204 -->
```canoa
import { sleep } from "std:time"

export async fn main() {
  await sleep(10)
}
```

## Time

`time.now()` is the wall clock: milliseconds since 1970 in UTC, as `Date.now()`.
`time.monotonic()` is a clock for measuring. It never goes back, also when somebody sets the
clock of the computer.

<!-- test: run -->
```canoa
import * as time from "std:time"

fn work(): int {
  let sum = 0
  for (const i of 0..<100000) {
    sum = (sum + i * i) % 1000003
  }
  return sum
}

export async fn main() {
  const start = time.monotonic()
  print(work())
  const elapsed = time.monotonic() - start
  print(elapsed >= 0.0)
  await time.sleep(20)
  print(time.monotonic() - start >= 20.0)
  print(time.now() > 1700000000000)
}
```

```text
368001
true
true
true
```

There is no calendar yet. For days and hours in UTC, whole numbers are enough:

<!-- test: run -->
```canoa
type Date = { year: int, month: int, day: int }

// The civil date of a day number that starts at 1970-01-01.
fn dateOf(days: int): Date {
  const shifted = days + 719468
  const era = Math.floor(shifted / 146097)
  const dayOfEra = shifted - era * 146097
  const yearOfEra = (
    dayOfEra - dayOfEra.div(1460) + dayOfEra.div(36524) - dayOfEra.div(146096)
  ).div(365)
  const dayOfYear = dayOfEra - (365 * yearOfEra + yearOfEra.div(4) - yearOfEra.div(100))
  const part = (5 * dayOfYear + 2).div(153)
  const month = part < 10 ? part + 3 : part - 9
  return {
    year: yearOfEra + era * 400 + (month <= 2 ? 1 : 0),
    month,
    day: dayOfYear - (153 * part + 2).div(5) + 1,
  }
}

fn two(n: int): string {
  return string(n).padStart(2, "0")
}

fn iso(milliseconds: int): string {
  const seconds = Math.floor(milliseconds / 1000)
  const days = Math.floor(seconds / 86400)
  const rest = seconds - days * 86400
  const { year, month, day } = dateOf(days)
  const clock = `${two(rest.div(3600))}:${two(rest.div(60) % 60)}:${two(rest % 60)}`
  return `${year}-${two(month)}-${two(day)}T${clock}Z`
}

export fn main() {
  print(iso(0))
  print(iso(951782400000))
  print(iso(1767225599999))
  print(iso(-1000))
}
```

```text
1970-01-01T00:00:00Z
2000-02-29T00:00:00Z
2025-12-31T23:59:59Z
1969-12-31T23:59:59Z
```

On a single target you can also call its own calendar, as
[chapter 24](24-calling-native-code.md) shows.

## Arguments and exit status

`main` can take the arguments and give the exit status:

<!-- test: shell -->
```sh
mkdir -p sum/src && cd sum
```

<!-- test: write canoa.json -->
```json
{ "name": "sum", "src": "src", "main": "main.cn", "targets": { "ts": { "platform": "node" } } }
```

<!-- test: write src/main.cn -->
```canoa
export fn main(args: string[]): int {
  if (args.length == 0) {
    print("usage: sum <number>...")
    return 2
  }
  let sum = 0.0
  for (const arg of args) {
    const value = float.parse(arg)
    if (value == null) {
      print(`"${arg}" is not a number`)
      return 1
    }
    sum += value
  }
  print(sum)
  return 0
}
```

<!-- test: shell -->
```sh
canoa run -- 1 2.5 -3
canoa run -- 1 two || echo "exit status $?"
canoa run || echo "exit status $?"
```

<!-- test: stdout -->
```text
0.5
"two" is not a number
exit status 1
usage: sum <number>...
exit status 2
```

What follows `--` goes to the program. Two functions do the same from any place in the
program:

- `process.args()` gives the arguments;
- `process.exit(status)` ends the program at once. Prefer to return from `main`: then all
  the code around the call still runs.

## Environment variables

`env.get(name)` gives a `string?`: `null` when the variable is not set.

<!-- test: write src/main.cn -->
```canoa
import * as env from "std:env"

type Config = { port: int, name: string }

fn load(): Result<Config, string> {
  const text = env.get("PORT") ?? "8080"
  const port = int.parse(text) ?? return .Err(`PORT is "${text}", not a number`)
  const name = env.get("APP_NAME") ?? return .Err("APP_NAME is not set")
  return .Ok({ port, name })
}

export fn main(): int {
  match (load()) {
    .Ok(config) => {
      print(`${config.name} on port ${config.port}`)
      return 0
    }
    .Err(problem) => {
      print(problem)
      return 1
    }
  }
}
```

<!-- test: shell -->
```sh
APP_NAME=shop canoa run
APP_NAME=shop PORT=x canoa run || echo "exit status $?"
canoa run || echo "exit status $?"
```

<!-- test: stdout -->
```text
shop on port 8080
PORT is "x", not a number
exit status 1
APP_NAME is not set
exit status 1
```

Read the environment once, at the start, into a record. The rest of the program then takes a
`Config` and is easy to test.

## HTML

`html.escape` makes a text safe inside an element or a quoted attribute. It replaces `&`,
`<`, `>`, `"` and `'`.

<!-- test: run -->
```canoa
import * as html from "std:html"

type Link = { title: string, url: string }

fn item({ title, url }: Link): string {
  return `<li><a href="${html.escape(url)}">${html.escape(title)}</a></li>`
}

fn page(title: string, links: Link[]): string {
  return `<h1>${html.escape(title)}</h1>\n<ul>\n${links.map(item).join("\n")}\n</ul>`
}

export fn main() {
  print(
    page("Q&A", [{ title: "a < b", url: "/compare?a=1&b=2" }, { title: "<script>", url: "/x" }]),
  )
}
```

```text
<h1>Q&amp;A</h1>
<ul>
<li><a href="/compare?a=1&amp;b=2">a &lt; b</a></li>
<li><a href="/x">&lt;script&gt;</a></li>
</ul>
```

It does not make a text safe inside `<script>` or `<style>`, or in an attribute without
quotes. It does not check a URL either: `javascript:` stays what it is.

## TextWriter

A `TextWriter` collects text. Several functions can write to one, with no strings in between:

<!-- test: run -->
```canoa
fn row(&out: TextWriter, cells: string[]) {
  out.write("|")
  for (const cell of cells) {
    out.write(" ")
    out.write(cell)
    out.write(" |")
  }
  out.write("\n")
}

fn table(head: string[], rows: string[][]): string {
  let out = TextWriter()
  row(&out, head)
  row(&out, head.map((_) => "---"))
  for (const cells of rows) {
    row(&out, cells)
  }
  return out.toString()
}

export fn main() {
  print(table(["name", "age"], [["Ana", "31"], ["Bob", "27"]]).trimEnd())
}
```

```text
| name | age |
| --- | --- |
| Ana | 31 |
| Bob | 27 |
```

For one function, `+=` on a `string` in a loop is just as fast:
[chapter 20](20-ownership-and-performance.md) explains why.

## What a target does not have

The compiler knows where each name exists. A project with a browser target cannot call
`env.get` in code for all targets:

<!-- test: write canoa.json -->
```json
{ "name": "sum", "src": "src", "main": "main.cn", "targets": { "ts": { "platform": "browser" } } }
```

<!-- test: shell -->
```sh
canoa check 2>&1 | grep -c "error\[" || true
```

<!-- test: stdout -->
```text
2
```

Write that code inside `#if`, with another branch for the browser.
[Chapter 23](23-platform-code.md) is about this.

## What is not in the library

Canoa 0.1 has no files, no sockets, no regular expressions, no calendar and no random
numbers. The ways to get them:

- write it in Canoa, when it is a calculation: a
  [random generator](29-cookbook.md#a-repeatable-random-generator) is ten lines;
- call the target: [chapter 24](24-calling-native-code.md) for all four,
  [chapter 25](25-typescript-libraries.md) for npm.

## Small functions to copy

Functions that TypeScript programmers look for, written with the prelude:

<!-- test: run -->
```canoa
fn clamp(x: int, low: int, high: int): int {
  return Math.max(low, Math.min(high, x))
}

fn sum(xs: int[]): int {
  return xs.reduce((total, x) => total + x, 0)
}

fn unique<T extends Hashable>(xs: T[]): T[] {
  return Set(xs).values()
}

fn groupBy<T, K extends Hashable>(xs: T[], key: (value: T) => K): Map<K, T[]> {
  let groups = Map<K, T[]>()
  for (const x of xs) {
    const k = key(x)
    let group = groups.get(k) ?? []
    group.push(x)
    groups.set(k, group)
  }
  return groups
}

fn chunk<T>(xs: T[], size: int): T[][] {
  return Array
    .filled(Math.ceil(xs.length / size), 0)
    .map((_, i) => xs.slice(i * size, (i + 1) * size))
}

fn zip<A, B>(xs: A[], ys: B[]): [A, B][] {
  return xs.slice(0, Math.min(xs.length, ys.length)).map((x, i) => [x, ys[i]])
}

fn capitalize(text: string): string {
  const first = text.at(0) ?? return text
  return string(first).toUpperCase() + text.slice(1)
}

export fn main() {
  print(clamp(12, 0, 10))
  print(sum([1, 2, 3]))
  print(unique([3, 1, 3, 2, 1]))
  print(groupBy(["ant", "bee", "ape"], (word) => word.slice(0, 1)))
  print(chunk([1, 2, 3, 4, 5], 2))
  print(zip(["a", "b", "c"], [1, 2]))
  print(capitalize("élan"))
}
```

```text
10
6
[3, 1, 2]
Map { "a": ["ant", "ape"], "b": ["bee"] }
[[1, 2], [3, 4], [5]]
[["a", 1], ["b", 2]]
Élan
```

## The prelude on one page

| Value | Members |
| --- | --- |
| global | `print`, `assert`, `assertEqual`, `trap`, `compare`, `Error` |
| `int` | `parse`, `div`, `MIN`, `MAX`; `int(x)` |
| `float` | `parse`, `toFixed`, `isNaN`, `isFinite`, `MAX`, `EPSILON`, `NaN`, `Infinity`; `float(x)` |
| `u8` ... `i64` | `div`, `wrap`, `MIN`, `MAX`; `u8(x)` |
| `Math` | `abs`, `sign`, `min`, `max`, `floor`, `ceil`, `trunc`, `round`, `sqrt`, `cbrt`, `hypot`, `sin` ... `atan2`, `exp`, `log`, `log2`, `log10`, `PI`, `E`, ... |
| `string` | `isEmpty`, `count`, `chars`, `at`, `slice`, `indexOf`, `lastIndexOf`, `includes`, `startsWith`, `endsWith`, `split`, `splitOnce`, `lines`, `trim`, `trimStart`, `trimEnd`, `replaceAll`, `toUpperCase`, `toLowerCase`, `padStart`, `padEnd`, `repeat`, `before`, `after`, `beforeLast`, `afterLast`, `stripPrefix`, `stripSuffix`, `bytes`, `fromUtf8` |
| `T[]` | `length`, `at`, `first`, `last`, `slice`, `concat`, `entries`, `map`, `filter`, `flatMap`, `reduce`, `forEach`, `some`, `every`, `find`, `findIndex`, `findLast`, `findLastIndex`, `count`, `includes`, `indexOf`, `lastIndexOf`, `join`, `min`, `max`, `toSorted`, `toReversed`; with a change: `push`, `pop`, `shift`, `unshift`, `splice`, `clear`, `swap`, `reverse`, `sort`, `sortBy` |
| `Map<K, V>` | `size`, `get`, `has`, `keys`, `values`, `entries`, `forEach`; with a change: `set`, `delete`, `clear` |
| `Set<T>` | `size`, `has`, `values`, `forEach`; with a change: `add`, `delete`, `clear` |
| `Result<T, E>` | `map`, `mapErr`, `ok`, `err` |
| `Bytes` | `from`, `toArray`, `length`, `slice` |
| `TextWriter` | `write`, `toString` |
| `Task` | `all` |

## Exercises

1. Write a program `greet` with the arguments `--name <name>` and `--times <n>` (default 1).
   Wrong arguments give a usage text and the status 2.
2. Write `fn weekday(milliseconds: int): string`. 1970-01-01 was a Thursday.

<details>
<summary>Answers</summary>

<!-- test: run 2 -->
```canoa
type Options = { name: string, times: int = 1 }

fn parse(args: string[]): Result<Options, string> {
  let name: string? = null
  let times = 1
  let i = 0
  while (i < args.length) {
    const value = args.at(i + 1) ?? return .Err(`${args[i]} needs a value`)
    match (args[i]) {
      "--name" => {
        name = value
      }
      "--times" => {
        times = int.parse(value) ?? return .Err(`"${value}" is not a number`)
      }
      _ => {
        return .Err(`unknown option ${args[i]}`)
      }
    }
    i += 2
  }
  return .Ok({ name: name ?? return .Err("--name is missing"), times })
}

export fn main(args: string[]): int {
  match (parse(args)) {
    .Ok({ name, times }) => {
      for (const _ of 0..<times) {
        print(`Hello, ${name}!`)
      }
      return 0
    }
    .Err(problem) => {
      print(`${problem}\nusage: greet --name <name> [--times <n>]`)
      return 2
    }
  }
}
```

```text
--name is missing
usage: greet --name <name> [--times <n>]
```

<!-- test: run -->
```canoa
fn weekday(milliseconds: int): string {
  const names = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"]
  const days = Math.floor(milliseconds / 86400000)
  return names[((days % 7) + 7) % 7]
}

export fn main() {
  print([0, 951782400000, -1].map(weekday))
}
```

```text
["Thu", "Tue", "Wed"]
```

</details>

---

[Previous: JSON](16-json.md) · [Contents](README.md) · [Next: Async](18-async.md)
