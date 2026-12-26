# 15. Testing

A test stands in the same file as the code it tests. `canoa test` runs the tests on every
target of the project and compares the results, so one test checks four programs.

## Contents

- [A first test](#a-first-test)
- [Run the tests](#run-the-tests)
- [When a test fails](#when-a-test-fails)
- [Compare values](#compare-values)
- [Test private functions](#test-private-functions)
- [Tests with a Result](#tests-with-a-result)
- [Tables of cases](#tables-of-cases)
- [Async tests](#async-tests)
- [State between tests](#state-between-tests)
- [Code that is easy to test](#code-that-is-easy-to-test)
- [Tests of traps](#tests-of-traps)
- [In CI](#in-ci)
- [Exercises](#exercises)

## A first test

<!-- test: test -->
```canoa
export fn slug(title: string): string {
  return title.trim().toLowerCase().replaceAll(" ", "-")
}

test "a slug has no spaces" {
  assertEqual(slug("Hello World"), "hello-world")
}

test "a slug has no space around it" {
  assertEqual(slug("  Canoa "), "canoa")
}
```

```text
ok a slug has no spaces
ok a slug has no space around it
```

- The name is a plain string, and no two tests of a package have the same.
- A test can stand in any module. A normal build leaves it out, so it costs nothing.
- Tests run in the order of the file.

## Run the tests

```sh
canoa test                   # on every target of canoa.json
canoa test --target ts       # on one target, for a quick answer
canoa test src/price.cn      # only the tests of one file
canoa test src/price.cn:12   # only the test at line 12
```

A result that differs between two targets is a failure of its own: the report shows one line
for each target. In daily work, `--target ts` is the fastest; let CI run them all.

## When a test fails

<!-- test: shell -->
```sh
mkdir -p slugs/src && cd slugs
```

<!-- test: write canoa.json -->
```json
{ "name": "slugs", "src": "src", "targets": { "ts": { "platform": "node" } } }
```

<!-- test: write src/slug.cn -->
```canoa
export fn slug(title: string): string {
  return title.toLowerCase().replaceAll(" ", "-")
}

test "a slug has no space around it" {
  assertEqual(slug(" Canoa "), "canoa")
}

test "a slug is lower case" {
  assertEqual(slug("Canoa"), "canoa")
}
```

<!-- test: shell -->
```sh
canoa test --target ts || echo "exit status $?"
```

<!-- test: stdout -->
```text
FAILED a slug has no space around it: expected "canoa", got "-canoa-" at slug.cn:6
ok a slug is lower case
exit status 1
```

The line names the values and the place: file and line. The other tests still run.

## Compare values

| Call | Fails when |
| --- | --- |
| `assertEqual(actual, expected)` | the values are not equal; the message shows both |
| `assert(condition)` | the condition is false |
| `assert(condition, "why")` | the same, with your text |

Prefer `assertEqual`: its message shows what the code really did. It compares whole values,
so one line checks a record, a list or a map:

<!-- test: test -->
```canoa
type Todo = { title: string, done: bool = false, tags: string[] = [] }

fn finish(todo: Todo): Todo {
  return { ...todo, done: true }
}

test "finish changes one field" {
  const todo: Todo = { title: "pack", tags: ["trip"] }
  assertEqual(finish(todo), { title: "pack", done: true, tags: ["trip"] })
  assertEqual(todo.done, false)
}

test "words are counted once" {
  assertEqual(Set("a b a".split(" ")).size, 2)
  assertEqual(Map([["a", 1]]), Map([["a", 1]]))
}
```

```text
ok finish changes one field
ok words are counted once
```

For a `float` that comes from a calculation, compare with a tolerance:

<!-- test: test -->
```canoa
fn near(a: float, b: float): bool {
  return Math.abs(a - b) < 0.000001
}

test "ten times one tenth" {
  let sum = 0.0
  for (const _ of 0..<10) {
    sum += 0.1
  }
  assert(sum != 1.0)
  assert(near(sum, 1.0), `the sum is ${sum}`)
}
```

```text
ok ten times one tenth
```

## Test private functions

A test is part of its module, so it sees private functions and types. There is no need to
export something only for a test.

## Tests with a Result

`try` does not work directly in a test, because a test returns nothing. Compare the whole
`Result`, or test its variant:

<!-- test: test -->
```canoa
fn parsePort(text: string): Result<int, string> {
  const port = int.parse(text) ?? return .Err(`"${text}" is not a number`)
  return port > 0 && port < 65536 ? .Ok(port) : .Err(`${port} is out of range`)
}

test "a port is read" {
  assertEqual(parsePort("80"), .Ok(80))
}

test "a wrong port gives a reason" {
  assertEqual(parsePort("x"), .Err("\"x\" is not a number"))
  assert(parsePort("70000") is .Err)
}
```

```text
ok a port is read
ok a wrong port gives a reason
```

When a test needs the value to go on, unwrap it: `parsePort("80").ok()!`. If it is missing,
the test fails there.

## Tables of cases

Many inputs, one rule: put the cases in an array.

<!-- test: test -->
```canoa
fn roman(n: int): string {
  const steps: [int, string][] = [[10, "X"], [9, "IX"], [5, "V"], [4, "IV"], [1, "I"]]
  let rest = n
  let out = ""
  for (const [value, text] of steps) {
    while (rest >= value) {
      out += text
      rest -= value
    }
  }
  return out
}

test "roman numbers" {
  const cases: [int, string][] = [[1, "I"], [4, "IV"], [9, "IX"], [14, "XIV"], [38, "XXXVIII"]]
  for (const [n, expected] of cases) {
    assertEqual(roman(n), expected)
  }
}
```

```text
ok roman numbers
```

You can also check a **property** that must hold for every input:

<!-- test: test -->
```canoa
fn encode(text: string): string {
  let out = ""
  let last: char? = null
  let count = 0
  for (const c of text) {
    if (c == last) {
      count++
      continue
    }
    if (last != null) {
      out += `${count}${last}`
    }
    last = c
    count = 1
  }
  return last != null ? `${out}${count}${last}` : out
}

fn decode(text: string): string {
  let out = ""
  let count = 0
  for (const c of text) {
    const digit = int.parse(string(c))
    if (digit != null) {
      count = count * 10 + digit
    } else {
      out += string(c).repeat(count)
      count = 0
    }
  }
  return out
}

test "decode is the opposite of encode" {
  for (const text of ["", "a", "aaa", "aabbbc", "ã ã ", "zzzzzzzzzzzz"]) {
    assertEqual(decode(encode(text)), text)
  }
}

test "runs get shorter" {
  assertEqual(encode("aaaaaaaaaaaab"), "12a1b")
}
```

```text
ok decode is the opposite of encode
ok runs get shorter
```

## Async tests

A test may use `await`:

<!-- test: test -->
```canoa
import * as time from "std:time"

async fn load(id: int): string {
  await time.sleep(5)
  return `page ${id}`
}

test "pages load together, in order" {
  const pages = await Task.all([1, 2, 3].map((id) => spawn load(id)))
  assertEqual(pages, ["page 1", "page 2", "page 3"])
}
```

```text
ok pages load together, in order
```

## State between tests

The tests of a run share the module state. A test that changes a top-level `let` changes it
for the next one. Give each test its own value where you can:

<!-- test: test -->
```canoa
type Store = { names: string[] = [] }

impl Store {
  fn add(&self, name: string): bool {
    if (self.names.includes(name)) {
      return false
    }
    self.names.push(name)
    return true
  }
}

test "a name is added once" {
  let store: Store = {}
  assert(store.add("Ana"))
  assert(!store.add("Ana"))
  assertEqual(store.names, ["Ana"])
}

test "a new store is empty" {
  const store: Store = {}
  assertEqual(store.names, [])
}
```

```text
ok a name is added once
ok a new store is empty
```

## Code that is easy to test

A function from values to values needs no preparation. Keep the clock, the network and the
screen at the edge, and pass in what they give:

<!-- test: test -->
```canoa
fn greeting(hour: int, name: string): string {
  const part = hour < 12 ? "morning" : hour < 18 ? "afternoon" : "evening"
  return `Good ${part}, ${name}`
}

fn retry(times: int, action: () => Result<string, string>): Result<string, string> {
  let last: Result<string, string> = .Err("never tried")
  for (const _ of 0..<times) {
    last = action()
    if (last is .Ok) {
      return last
    }
  }
  return last
}

test "the greeting follows the hour" {
  assertEqual(greeting(9, "Ana"), "Good morning, Ana")
  assertEqual(greeting(20, "Ana"), "Good evening, Ana")
}

test "retry stops at the first success" {
  let calls = 0
  const result = retry(5, () => {
    calls++
    return calls == 3 ? .Ok("done") : .Err("busy")
  })
  assertEqual(result, .Ok("done"))
  assertEqual(calls, 3)
}
```

```text
ok the greeting follows the hour
ok retry stops at the first success
```

`greeting` takes the hour; `main` reads the clock. `retry` takes the action, so the test
gives it a small lambda that counts. No mock library is needed.

## Tests of traps

A trap inside the code under test fails the test, with the text of the trap. There is no
"expect a trap". When a wrong input is part of the contract, return a `Result` and test that.

## In CI

```sh
canoa fmt --check
canoa check
canoa test
```

All three end with a status other than 0 when something is wrong. `canoa test` needs the
tools of each target; [chapter 28](28-toolchain.md) lists them.

## Exercises

1. Write `fn wrap(text: string, width: int): string[]` that breaks a text into lines at
   spaces, and tests for it: an empty text, a text that fits, a word longer than the width.
2. Write a property test for it: joining the lines with a space gives the original text.

<details>
<summary>Answers</summary>

<!-- test: test -->
```canoa
fn wrap(text: string, width: int): string[] {
  let lines: string[] = []
  let line = ""
  for (const word of text.split(" ")) {
    if (line.isEmpty) {
      line = word
    } else if (line.count() + 1 + word.count() <= width) {
      line += ` ${word}`
    } else {
      lines.push(line)
      line = word
    }
  }
  if (!line.isEmpty) {
    lines.push(line)
  }
  return lines
}

test "wrap breaks at spaces" {
  assertEqual(wrap("", 10), [])
  assertEqual(wrap("fits here", 10), ["fits here"])
  assertEqual(wrap("one two three", 7), ["one two", "three"])
  assertEqual(wrap("an extraordinary day", 6), ["an", "extraordinary", "day"])
}

test "wrap loses nothing" {
  const text = "the quick brown fox jumps over the lazy dog"
  for (const width of 1..=50) {
    assertEqual(wrap(text, width).join(" "), text)
  }
}
```

```text
ok wrap breaks at spaces
ok wrap loses nothing
```

</details>

---

[Previous: Modules and packages](14-modules.md) · [Contents](README.md) · [Next: JSON](16-json.md)
