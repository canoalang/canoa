# 13. Errors

Two different things go wrong in a program:

- **Something you expect**: bad input, a missing file, a server that is down. The function
  says so in its type and returns a `Result`. The caller must look at it.
- **A bug**: an index outside the array, a broken assumption. The program stops with a
  **trap**.

Canoa has no exceptions, so there is no hidden way out of a function.

## Contents

- [A function that can fail](#a-function-that-can-fail)
- [Handle a Result](#handle-a-result)
- [Pass the error on with try](#pass-the-error-on-with-try)
- [The type Error](#the-type-error)
- [Your own error types](#your-own-error-types)
- [Convert between error types](#convert-between-error-types)
- [Optional or Result?](#optional-or-result)
- [Work with many results](#work-with-many-results)
- [A Result cannot be forgotten](#a-result-cannot-be-forgotten)
- [Traps](#traps)
- [assert and trap](#assert-and-trap)
- [Errors in main](#errors-in-main)
- [A complete example](#a-complete-example)
- [Reference](#reference)
- [Exercises](#exercises)

## A function that can fail

`Result<T, E>` is `.Ok(value)` with a `T`, or `.Err(error)` with an `E`.

<!-- test: run -->
```canoa
fn parsePort(text: string): Result<int, string> {
  const port = int.parse(text) ?? return .Err(`"${text}" is not a number`)
  if (port < 1 || port > 65535) {
    return .Err(`${port} is not between 1 and 65535`)
  }
  return .Ok(port)
}

export fn main() {
  print(parsePort("8080"))
  print(parsePort("80a"))
  print(parsePort("99999"))
}
```

```text
Ok(8080)
Err("\"80a\" is not a number")
Err("99999 is not between 1 and 65535")
```

The error can have any type. A `string` is fine for a message that a person reads.

## Handle a Result

`match` handles both cases. The compiler does not let you use the value without looking.

<!-- test: run -->
```canoa
fn parsePort(text: string): Result<int, string> {
  const port = int.parse(text) ?? return .Err(`"${text}" is not a number`)
  return .Ok(port)
}

fn describe(text: string): string {
  return match (parsePort(text)) {
    .Ok(port) => `listening on ${port}`,
    .Err(message) => `cannot start: ${message}`,
  }
}

export fn main() {
  print(describe("8080"))
  print(describe("x"))
}
```

```text
listening on 8080
cannot start: "x" is not a number
```

When the rest of the function needs the value, let the error arm leave. The happy path then
stays at the left:

<!-- test: run -->
```canoa
fn parsePort(text: string): Result<int, string> {
  const port = int.parse(text) ?? return .Err(`"${text}" is not a number`)
  return .Ok(port)
}

export fn main() {
  const port = match (parsePort("3000")) {
    .Ok(value) => value,
    .Err(message) => {
      print(message)
      return
    }
  }
  print(port + 1)
}
```

```text
3001
```

Short forms, when you do not need both cases:

<!-- test: run -->
```canoa
fn half(n: int): Result<int, string> {
  return n % 2 == 0 ? .Ok(n.div(2)) : .Err(`${n} is odd`)
}

export fn main() {
  print(half(10).ok() ?? 0)
  print(half(7).ok() ?? 0)
  print(half(7).err())
  if (half(7) is .Err) {
    print("7 has no half")
  }
}
```

```text
5
0
7 is odd
7 has no half
```

`r.ok()` turns a `Result` into an optional and forgets the reason. `r.err()` is the reason,
or `null`.

## Pass the error on with try

`try` gives the value of an `.Ok`. For an `.Err`, it returns that error from the function. It
is short for the `match` above with `return .Err(error)`:

<!-- test: run -->
```canoa
type Server = { host: string, port: int }

fn parsePort(text: string): Result<int, string> {
  const port = int.parse(text) ?? return .Err(`"${text}" is not a number`)
  return .Ok(port)
}

fn parseServer(text: string): Result<Server, string> {
  const [host, port] = text.splitOnce(":") ?? return .Err(`no port in "${text}"`)
  return .Ok({ host, port: try parsePort(port) })
}

fn parseAll(text: string): Result<Server[], string> {
  let servers: Server[] = []
  for (const part of text.split(",")) {
    servers.push(try parseServer(part.trim()))
  }
  return .Ok(servers)
}

export fn main() {
  print(parseAll("a:80, b:443"))
  print(parseAll("a:80, b"))
  print(parseAll("a:80, b:x"))
}
```

```text
Ok([{ host: "a", port: 80 }, { host: "b", port: 443 }])
Err("no port in \"b\"")
Err("\"x\" is not a number")
```

- `try` is visible, so a reader sees each place where the function may end.
- It works only in a function that returns a `Result`. `main` and a `test` do not; use
  `match` there.
- `try` works on a `Result` and not on an optional. For an optional, write
  `?? return .Err(...)` and say what was missing.

<!-- test: error CN2619 -->
```canoa
fn parse(text: string): Result<int, string> {
  return .Ok(int.parse(text) ?? return .Err("no number"))
}

export fn main() {
  const n = try parse("5")
  print(n)
}
```

## The type Error

`Error("message")` is the general error type. Use it when the caller only needs a text. It
has a `name` and a `message`.

<!-- test: run -->
```canoa
fn open(path: string): Result<string, Error> {
  if (!path.endsWith(".txt")) {
    return .Err(Error(`cannot open ${path}`))
  }
  return .Ok("contents")
}

export fn main() {
  match (open("notes.pdf")) {
    .Ok(text) => print(text),
    .Err(error) => {
      print(error.message)
      print(error.name)
    }
  }
}
```

```text
cannot open notes.pdf
Error
```

`try` turns another error into an `Error` by itself when the error has a text. This lets one
function use several libraries, each with its own error type:

<!-- test: run -->
```canoa
import * as json from "std:json"

type Settings = { port: int, name: string = "app" }

fn check(settings: Settings): Result<Settings, string> {
  return settings.port > 0 ? .Ok(settings) : .Err("the port must be positive")
}

fn load(text: string): Result<Settings, Error> {
  const settings = try json.decode<Settings>(text)
  return .Ok(try check(settings))
}

fn show(text: string): string {
  return match (load(text)) {
    .Ok(settings) => `${settings.name} on ${settings.port}`,
    .Err(error) => `error: ${error.message}`,
  }
}

export fn main() {
  print(show(`{"port": 80}`))
  print(show(`{"port": 0}`))
  print(show(`{"port": "x"}`))
  print(show("{"))
}
```

```text
app on 80
error: the port must be positive
error: { message: "expected a number, found a string", path: "$.port" }
error: { message: "invalid JSON", path: "$" }
```

## Your own error types

When the caller must react to each reason, make the reasons an enum. The caller then gets
the same check as for every enum: no case is forgotten.

<!-- test: run -->
```canoa
enum TransferError { UnknownAccount(name: string), NotEnough(missing: int), SameAccount }

fn transfer(&accounts: Map<string, int>, from: string, to: string, cents: int): Result<
  int,
  TransferError,
> {
  if (from == to) {
    return .Err(.SameAccount)
  }
  const available = accounts.get(from) ?? return .Err(.UnknownAccount(from))
  const target = accounts.get(to) ?? return .Err(.UnknownAccount(to))
  if (available < cents) {
    return .Err(.NotEnough(cents - available))
  }
  accounts.set(from, available - cents)
  accounts.set(to, target + cents)
  return .Ok(available - cents)
}

fn explain(error: TransferError): string {
  return match (error) {
    .UnknownAccount(name) => `there is no account ${name}`,
    .NotEnough(missing) => `${missing} cents are missing`,
    .SameAccount => "choose two accounts",
  }
}

export fn main() {
  let accounts = Map([["ana", 500], ["bob", 0]])
  const steps: [string, string, int][] = [
    ["ana", "bob", 200],
    ["ana", "bob", 400],
    ["ana", "eva", 1],
    ["ana", "ana", 1],
  ]
  for (const [from, to, cents] of steps) {
    match (transfer(&accounts, from, to, cents)) {
      .Ok(left) => print(`done, ${left} left`),
      .Err(error) => print(explain(error)),
    }
  }
  print(accounts)
}
```

```text
done, 300 left
100 cents are missing
there is no account eva
choose two accounts
Map { "ana": 300, "bob": 200 }
```

Notice the order: all checks first, then all changes. When the function returns an error,
nothing has changed.

## Convert between error types

`mapErr` changes the error and keeps the value; `map` changes the value and keeps the error.
Use `mapErr` before `try` when the two error types differ:

<!-- test: run -->
```canoa
enum ConfigError { Missing(key: string), Invalid(key: string, reason: string) }

fn number(text: string): Result<int, string> {
  return .Ok(int.parse(text) ?? return .Err(`"${text}" is not a number`))
}

fn readInt(config: Map<string, string>, key: string): Result<int, ConfigError> {
  const text = config.get(key) ?? return .Err(.Missing(key))
  return .Ok(try number(text).mapErr((reason) => ConfigError.Invalid(key, reason)))
}

export fn main() {
  const config = Map([["width", "80"], ["height", "tall"]])
  print(readInt(config, "width").map((n) => n * 2))
  print(readInt(config, "height"))
  print(readInt(config, "depth"))
}
```

```text
Ok(160)
Err(Invalid("height", "\"tall\" is not a number"))
Err(Missing("depth"))
```

## Optional or Result?

| The caller needs | Return |
| --- | --- |
| only "is there one?" | `T?` |
| a text to show or log | `Result<T, string>` or `Result<T, Error>` |
| to do something different for each reason | `Result<T, SomeEnum>` |
| nothing, because it cannot happen | `T`, and trap when it does |

## Work with many results

Stop at the first error with a loop and `try`, as in `parseAll` above. To collect all the
errors instead, keep two lists:

<!-- test: run -->
```canoa
type Report = { values: int[] = [], problems: string[] = [] }

fn number(text: string): Result<int, string> {
  return .Ok(int.parse(text) ?? return .Err(`"${text}" is not a number`))
}

fn readAll(texts: string[]): Report {
  let report: Report = {}
  for (const [i, text] of texts.entries()) {
    match (number(text)) {
      .Ok(value) => report.values.push(value),
      .Err(problem) => report.problems.push(`line ${i + 1}: ${problem}`),
    }
  }
  return report
}

export fn main() {
  const report = readAll(["1", "two", "3", ""])
  print(report.values)
  for (const problem of report.problems) {
    print(problem)
  }
}
```

```text
[1, 3]
line 2: "two" is not a number
line 4: "" is not a number
```

This is what a good form or import does: the user sees every problem at once.

## A Result cannot be forgotten

A call whose `Result` is not used is an error:

<!-- test: error CN2615 -->
```canoa
fn save(text: string): Result<void, string> {
  return text.isEmpty ? .Err("nothing to save") : .Ok()
}

export fn main() {
  save("")
}
```

When you really do not care, say so with `_ =`:

<!-- test: run -->
```canoa
fn save(text: string): Result<void, string> {
  return text.isEmpty ? .Err("nothing to save") : .Ok()
}

export fn main() {
  _ = save("")
  print("goes on")
}
```

```text
goes on
```

`Result<void, E>` is the type of an action that gives nothing back. Its success is `.Ok()`.

## Traps

A trap ends the program. It writes one line to standard error, and the exit status is 70.

<!-- test: run 70 -->
```canoa
fn average(xs: int[]): int {
  return xs.reduce((sum, x) => sum + x, 0).div(xs.length)
}

export fn main() {
  print(average([2, 4]))
  print(average([]))
  print("never printed")
}
```

```text
3
```

The line here is `canoa: trap: division by zero`. The texts are the same on every target:

| Line | Cause |
| --- | --- |
| `index out of range` | `xs[i]` with a wrong `i` |
| `null value` | `x!` when `x` is `null` |
| `integer overflow` | an `int` result outside its range |
| `division by zero` | `a.div(0)`, `a % 0` on `int` |
| `conversion out of range` | `u8(300)`, `Math.floor` of a huge number |
| `negative exponent` | `2 ** -1` on `int` |
| `invalid argument` | for example a range step of 0 |
| `assertion failed` | `assert(false)` |
| `foreign exception` | native code threw |
| your text | `trap("your text")` |

You cannot catch a trap, and you should not want to: after a bug, the state of the program is
not what the code believes. The library stops a trap in three places only: in a
[task](18-async.md), in a request of the [HTTP server](27-http.md), and in a
[test](15-testing.md). Swift cannot stop a trap, so there a trap in a task
[ends the program](18-async.md#traps-in-tasks).

## assert and trap

State what must be true, close to where it matters:

<!-- test: run 70 -->
```canoa
fn setVolume(percent: int): string {
  assert(percent >= 0 && percent <= 100, `the volume is ${percent}`)
  return `volume ${percent}%`
}

export fn main() {
  print(setVolume(40))
  print(setVolume(140))
}
```

```text
volume 40%
```

`trap("why")` has the type `never`, so it fits wherever a value is expected:

<!-- test: run -->
```canoa
enum Color { Red, Green, Blue }

fn fromCode(code: int): Color {
  return match (code) {
    0 => .Red,
    1 => .Green,
    2 => .Blue,
    _ => trap(`no color has the code ${code}`),
  }
}

export fn main() {
  print(fromCode(2))
  const names = ["Ana"]
  print(names.first() ?? trap("the list is filled at the start"))
}
```

```text
Blue
Ana
```

Never trap on input from outside. Wrong input is normal; return a `Result`.

## Errors in main

`main` handles what nobody else did. Let it return the exit status: 0 for success, another
number for failure.

<!-- test: run 1 -->
```canoa
fn run(args: string[]): Result<string, string> {
  const name = args.first() ?? return .Err("usage: hello <name>")
  return .Ok(`Hello, ${name}`)
}

export fn main(args: string[]): int {
  match (run(args)) {
    .Ok(text) => {
      print(text)
      return 0
    }
    .Err(message) => {
      print(message)
      return 1
    }
  }
}
```

```text
usage: hello <name>
```

With this shape the work is in `run`, where `try` works, and `main` only reports.

## A complete example

A small file format: one `key = value` for each line, with comments.

<!-- test: run -->
```canoa
type Problem = { line: int, text: string }

type Config = { width: int, title: string }

fn parsePairs(source: string): Result<Map<string, string>, Problem> {
  let pairs = Map<string, string>()
  for (const [i, raw] of source.lines().entries()) {
    const line = raw.trim()
    if (line.isEmpty || line.startsWith("#")) {
      continue
    }
    const [key, value] =
      line.splitOnce("=") ?? return .Err({ line: i + 1, text: `no "=" in "${line}"` })
    pairs.set(key.trim(), value.trim())
  }
  return .Ok(pairs)
}

fn parseConfig(source: string): Result<Config, string> {
  const pairs = try parsePairs(source).mapErr((p) => `line ${p.line}: ${p.text}`)
  const text = pairs.get("width") ?? return .Err("width is missing")
  const width = int.parse(text) ?? return .Err(`width: "${text}" is not a number`)
  return .Ok({ width, title: pairs.get("title") ?? "Untitled" })
}

export fn main() {
  print(parseConfig("# size\nwidth = 80\ntitle = Log"))
  print(parseConfig("width = 80\ntitle"))
  print(parseConfig("title = Log"))
  print(parseConfig("width = wide"))
}
```

```text
Ok({ width: 80, title: "Log" })
Err("line 2: no \"=\" in \"title\"")
Err("width is missing")
Err("width: \"wide\" is not a number")
```

## Reference

| Form | Meaning |
| --- | --- |
| `.Ok(value)`, `.Err(error)` | make a `Result` |
| `try r` | the value, or return the error |
| `r.map(f)`, `r.mapErr(f)` | change the value, or the error |
| `r.ok()`, `r.err()` | an optional |
| `r is .Ok` | a `bool` |
| `_ = f()` | drop a result on purpose |
| `Error(text)`, `e.message`, `e.name` | the general error |
| `x ?? return .Err(...)` | from an optional to a `Result` |
| `assert(condition, text)` | trap when it is false |
| `trap(text)` | trap |

## Exercises

1. Write `parseTime(text: string): Result<int, string>` that turns `"09:30"` into minutes and
   gives a clear message for `"9h"` and `"25:00"`.
2. Write `first<T, E>(results: Result<T, E>[]): T?` that gives the first success.
3. Change `transfer` so that an amount of zero or less is a new error, and let the compiler
   show you what else must change.

<details>
<summary>Answers to 1 and 2</summary>

<!-- test: run -->
```canoa
fn part(text: string, name: string, limit: int): Result<int, string> {
  const n = int.parse(text) ?? return .Err(`the ${name} "${text}" is not a number`)
  if (n < 0 || n >= limit) {
    return .Err(`the ${name} ${n} is not below ${limit}`)
  }
  return .Ok(n)
}

fn parseTime(text: string): Result<int, string> {
  const [hour, minute] = text.splitOnce(":") ?? return .Err(`"${text}" has no ":"`)
  return .Ok(try part(hour, "hour", 24) * 60 + try part(minute, "minute", 60))
}

fn first<T, E>(results: Result<T, E>[]): T? {
  for (const result of results) {
    if (result is .Ok) {
      return result.value
    }
  }
  return null
}

export fn main() {
  for (const text of ["09:30", "9h", "25:00", "10:xx"]) {
    print(parseTime(text))
  }
  print(first([parseTime("x"), parseTime("01:00")]))
}
```

```text
Ok(570)
Err("\"9h\" has no \":\"")
Err("the hour 25 is not below 24")
Err("the minute \"xx\" is not a number")
60
```

</details>

---

[Previous: Methods](12-methods.md) · [Contents](README.md) · [Next: Modules and packages](14-modules.md)
