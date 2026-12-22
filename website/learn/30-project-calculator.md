# 30. Project: a calculator language

This chapter builds a small language, from the text to the answer: `sqrt(w ^ 2 + h ^ 2)` is
cut into tokens, the tokens become a tree, and the tree becomes a number. Then the same tree
is printed, simplified and translated to instructions for a small machine.

Compilers, query languages, template engines and config formats are all built from these
parts. You need [enums](08-enums-and-match.md), [methods](12-methods.md),
[errors](13-errors.md), [modules](14-modules.md) and [tests](15-testing.md).

## Contents

- [The plan](#the-plan)
- [Step 1: the smallest calculator](#step-1-the-smallest-calculator)
- [Step 2: a project and its tokens](#step-2-a-project-and-its-tokens)
- [Step 3: a tree and its parser](#step-3-a-tree-and-its-parser)
- [Step 4: work out the value](#step-4-work-out-the-value)
- [Step 5: print a tree](#step-5-print-a-tree)
- [Step 6: fold constants](#step-6-fold-constants)
- [Step 7: compile to a stack machine](#step-7-compile-to-a-stack-machine)
- [Step 8: use the machine](#step-8-use-the-machine)
- [Step 9: four targets](#step-9-four-targets)
- [What you built](#what-you-built)
- [Go further](#go-further)

## The plan

The finished program takes lines as arguments. A line is a formula, or a name and a formula:

```txt
$ canoa run -- "w = 3" "h = w + 1" "sqrt(w ^ 2 + h ^ 2)"
5
$ canoa run -- "2 * (3 + wide)"
2 * (3 + wide)
         ^ "wide" has no value
```

Each part takes the result of the part before it:

```txt
text ──lex──> tokens ──parse──> tree ──value──> number
                                  │
                                  ├──show──> text again
                                  ├──fold──> a smaller tree
                                  └──compile──> code ──run──> number
```

A part is a function from a value to a value. No part reads a file or prints, so each one
has tests of its own.

## Step 1: the smallest calculator

**Goal:** `1 + 2 * 3` gives 7, in one module and with no tree at all.

Write down the grammar first. `{ ... }` means "any number of times":

```txt
sum     = product { ("+" | "-") product }
product = atom { ("*" | "/") atom }
atom    = number | "(" sum ")"
```

Then write one method for each line. This is **recursive descent**: the methods call each
other in the way in which the rules name each other.

<!-- test: run -->
```canoa
type Reader = { chars: char[], at: int = 0 }

impl Reader {
  // The next character that is not a space, without taking it.
  fn peek(&self): char? {
    while (self.chars.at(self.at) == ' ') {
      self.at++
    }
    return self.chars.at(self.at)
  }

  fn take(&self, wanted: char): bool {
    if (self.peek() != wanted) {
      return false
    }
    self.at++
    return true
  }

  fn sum(&self): Result<float, string> {
    let total = try self.product()
    while (true) {
      if (self.take('+')) {
        total += try self.product()
      } else if (self.take('-')) {
        total -= try self.product()
      } else {
        return .Ok(total)
      }
    }
  }

  fn product(&self): Result<float, string> {
    let total = try self.atom()
    while (true) {
      if (self.take('*')) {
        total *= try self.atom()
      } else if (self.take('/')) {
        total /= try self.atom()
      } else {
        return .Ok(total)
      }
    }
  }

  fn atom(&self): Result<float, string> {
    if (self.take('(')) {
      const inner = try self.sum()
      return self.take(')') ? .Ok(inner) : .Err("a \")\" is missing")
    }
    let digits = ""
    let c = self.peek()
    while (c != null && (c >= '0' && c <= '9' || c == '.')) {
      digits += string(c)
      self.at++
      c = self.chars.at(self.at)
    }
    return .Ok(float.parse(digits) ?? return .Err(`a number is missing at ${self.at}`))
  }
}

fn calculate(text: string): Result<float, string> {
  let reader: Reader = { chars: text.chars() }
  const value = try reader.sum()
  const rest = reader.peek()
  return rest == null ? .Ok(value) : .Err(`unexpected "${rest}" at ${reader.at}`)
}

export fn main() {
  for (const text of ["1 + 2 * 3", "(1 + 2) * 3", "10 - 4 - 3", "2 * (3", "2 + ", "2 3"]) {
    print(`${text.padEnd(12)} ${calculate(text)}`)
  }
}
```

```text
1 + 2 * 3    Ok(7)
(1 + 2) * 3  Ok(9)
10 - 4 - 3   Ok(3)
2 * (3       Err("a \")\" is missing")
2 +          Err("a number is missing at 4")
2 3          Err("unexpected \"3\" at 2")
```

- `*` binds more strongly than `+` because `sum` asks `product` for its operands. By the
  time `sum` sees a `+`, the products on both sides are done.
- The loop makes the operators group from the left: `10 - 4 - 3` is `(10 - 4) - 3`.
- `&self` says that a method moves the reader forward. `try` passes the first problem up
  through all the methods, so none of them needs a check of its own.

This is a complete program, and for some tasks it is enough. But it calculates while it
reads. It cannot show the formula, simplify it, or run it again with another value. For
that, the reader must return the *structure* of the formula and leave the calculation to
someone else.

## Step 2: a project and its tokens

**Goal:** a project, and a function `lex` that cuts a line into words of the language.

<!-- test: shell -->
```sh
mkdir -p calc/src && cd calc
```

<!-- test: write canoa.json -->
```json
{
  "name": "calc",
  "src": "src",
  "main": "main.cn",
  "targets": {
    "ts": { "platform": "node" },
    "rust": {},
    "swift": { "module": "Calc" },
    "kotlin": { "package": "calc", "platform": "jvm" }
  }
}
```

A **token** is the smallest piece that means something: a number, a name, an operator, a
bracket. With tokens, the parser never sees a space or a digit. Each token remembers where
it began, because a good error message needs the position later. The module `src/token.cn`:

<!-- test: write src/token.cn -->
```canoa
export type Problem = { at: int, text: string }

impl Problem {
  fn show(self, line: string): string {
    return `${line}\n${" ".repeat(self.at)}^ ${self.text}`
  }
}

export enum Op: string { Add = "+", Sub = "-", Mul = "*", Div = "/", Rem = "%", Pow = "^" }

export enum Kind {
  Num(value: float),
  Name(name: string),
  Operator(op: Op),
  Open,
  Close,
  Comma,
  Equals,
  End,
}

export type Token = { kind: Kind, at: int }

fn isDigit(c: char): bool {
  return c >= '0' && c <= '9'
}

fn isLetter(c: char): bool {
  return c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z' || c == '_'
}

fn endOf(chars: char[], start: int, belongs: (c: char) => bool): int {
  let i = start
  while (i < chars.length && belongs(chars[i])) {
    i++
  }
  return i
}

export fn lex(line: string): Result<Token[], Problem> {
  const chars = line.chars()
  let tokens: Token[] = []
  let i = 0
  while (i < chars.length) {
    const at = i
    const c = chars[i]
    if (c == ' ') {
      i++
    } else if (isDigit(c)) {
      i = endOf(chars, i, (c) => isDigit(c) || c == '.')
      const text = line.slice(at, i)
      const value = float.parse(text) ?? return .Err({ at, text: `"${text}" is not a number` })
      tokens.push({ kind: .Num(value), at })
    } else if (isLetter(c)) {
      i = endOf(chars, i, (c) => isLetter(c) || isDigit(c))
      tokens.push({ kind: .Name(line.slice(at, i)), at })
    } else {
      i++
      tokens.push({ kind: symbol(c) ?? return .Err({ at, text: `unexpected "${c}"` }), at })
    }
  }
  tokens.push({ kind: .End, at: chars.length })
  return .Ok(tokens)
}

fn symbol(c: char): Kind? {
  return match (c) {
    '(' => .Open,
    ')' => .Close,
    ',' => .Comma,
    '=' => .Equals,
    _ => .Operator(Op.from(string(c)) ?? return null),
  }
}

test "a line becomes tokens" {
  const kinds = lex("2 * (x1 + 0.5)").map((tokens) => tokens.map((t) => t.kind))
  assertEqual(
    kinds,
    .Ok([.Num(2), .Operator(.Mul), .Open, .Name("x1"), .Operator(.Add), .Num(0.5), .Close, .End]),
  )
}

test "a wrong character has a position" {
  assertEqual(lex("2 $ 3"), .Err({ at: 2, text: "unexpected \"$\"" }))
  assertEqual(lex("1 + 2.3.4"), .Err({ at: 4, text: "\"2.3.4\" is not a number" }))
}
```

- `Kind` is an enum with data: a number token has its value, a name token has its text.
- `Op` has raw values, so `Op.from("+")` finds the operator and `` `${op}` `` prints it
  again. The table of the symbols exists once.
- `endOf` takes the question as a function. Numbers and names use the same loop.
- The last token is always `.End`. The parser can look at the next token without asking if
  there is one.
- `chars()` is taken once. `line.at(i)` in the loop would walk the text from its start each
  time.
- `Problem` holds the position and the reason. `show` puts a caret under the place. It
  counts characters, so the caret is right as long as each character is one column wide.

For now, the program in `src/main.cn` shows the tokens:

<!-- test: write src/main.cn -->
```canoa
import { lex } from "./token"

export fn main(lines: string[]) {
  for (const line of lines) {
    match (lex(line)) {
      .Ok(tokens) => print(tokens.map((token) => token.kind)),
      .Err(problem) => print(problem.show(line)),
    }
  }
}
```

Run it, and run the tests. `--target ts` is the quickest:

<!-- test: shell -->
```sh
canoa run -- "w = 3" "2 $ 3"
canoa test --target ts
```

<!-- test: stdout -->
```text
[Name("w"), Equals, Num(3), End]
2 $ 3
  ^ unexpected "$"
ok a line becomes tokens
ok a wrong character has a position
```

## Step 3: a tree and its parser

**Goal:** a value that is the structure of a formula. The module `src/tree.cn`:

<!-- test: write src/tree.cn -->
```canoa
import { Op } from "./token"

export enum Expr {
  Num(value: float),
  Name(name: string, at: int),
  Negate(inner: Expr),
  Binary(op: Op, left: Expr, right: Expr, at: int),
  Call(name: string, args: Expr[], at: int),
}

export enum Line { Set(name: string, value: Expr), Show(value: Expr) }
```

An expression holds expressions, so the enum contains itself. `at` is the place to point at
when this node fails later. A number and a minus cannot fail, so they have none. There is no
node for brackets: the shape of the tree already says what belongs together.

The grammar of step 1 needs one method for each level of strength. With `^`, `%` and a minus
in front, that would be five. A **Pratt parser** has one method for all of them and a table
of numbers. `expression(floor)` reads operators only while they are at least as strong as
`floor`:

```txt
1 + 2 * 3 - 4        expression(0) reads 1
    ^                + has 1, enough: read the right side with expression(2)
        ^              reads 2; * has 2, enough: read the right side with expression(3)
            ^            reads 3; - has 1, too weak: give back 3
                       * is done: 2 * 3; - is too weak: give it back
            ^        + is done: 1 + (2 * 3); - has 1, enough: go on
```

The right side gets `power + 1`, so an operator of the same strength ends it: that groups
from the left. For `^` the right side gets the same number, which groups from the right, as
mathematics does. The module `src/parse.cn`:

<!-- test: write src/parse.cn -->
```canoa
import { Kind, lex, Op, Problem, Token } from "./token"
import { Expr, Line } from "./tree"

type Parser = { tokens: Token[], next: int = 0 }

// How strongly an operator holds its operands.
export fn power(op: Op): int {
  return match (op) {
    .Add | .Sub => 1,
    .Mul | .Div | .Rem => 2,
    .Pow => 4,
  }
}

// `-a * b` is `(-a) * b`, and `-a ^ b` is `-(a ^ b)`.
export const negatePower = 3

impl Parser {
  fn peek(self): Token {
    return self.tokens[self.next]
  }

  fn expect(&self, kind: Kind, name: string): Result<void, Problem> {
    const token = self.peek()
    if (token.kind != kind) {
      return .Err({ at: token.at, text: `expected ${name}` })
    }
    self.next++
    return .Ok()
  }

  fn expression(&self, floor: int): Result<Expr, Problem> {
    let left = try self.operand()
    while (true) {
      const { kind, at } = self.peek()
      const op = match (kind) {
        .Operator(op) if (power(op) >= floor) => op,
        _ => {
          return .Ok(left)
        }
      }
      self.next++
      const right = try self.expression(op == .Pow ? power(op) : power(op) + 1)
      left = .Binary(op, left, right, at)
    }
  }

  fn operand(&self): Result<Expr, Problem> {
    const { kind, at } = self.peek()
    match (kind) {
      .Num(value) => {
        self.next++
        return .Ok(.Num(value))
      }
      .Name(name) => {
        self.next++
        return self.peek().kind == .Open
          ? .Ok(.Call(name, try self.args(), at))
          : .Ok(.Name(name, at))
      }
      .Operator(.Sub) => {
        self.next++
        return .Ok(.Negate(try self.expression(negatePower)))
      }
      .Open => {
        self.next++
        const inner = try self.expression(0)
        try self.expect(.Close, "\")\"")
        return .Ok(inner)
      }
      _ => {
        return .Err({ at, text: "expected a number, a name or \"(\"" })
      }
    }
  }

  fn args(&self): Result<Expr[], Problem> {
    try self.expect(.Open, "\"(\"")
    let args: Expr[] = []
    while (self.peek().kind != .Close) {
      if (args.length > 0) {
        try self.expect(.Comma, "\",\" or \")\"")
      }
      args.push(try self.expression(0))
    }
    self.next++
    return .Ok(args)
  }
}

export fn parseLine(line: string): Result<Line, Problem> {
  let parser: Parser = { tokens: try lex(line) }
  let target: string? = null
  match (parser.tokens[0].kind) {
    .Name(name) if (parser.tokens[1].kind == .Equals) => {
      target = name
      parser.next = 2
    }
    _ => {}
  }
  const value = try parser.expression(0)
  const end = parser.peek()
  if (end.kind != .End) {
    return .Err({ at: end.at, text: "expected an operator or the end" })
  }
  return .Ok(target != null ? .Set(target, value) : .Show(value))
}

export fn parse(text: string): Result<Expr, Problem> {
  return match (try parseLine(text)) {
    .Show(value) => .Ok(value),
    .Set(_, _) => .Err({ at: 0, text: "expected an expression" }),
  }
}

test "stronger operators end up deeper in the tree" {
  assertEqual(
    parse("1 - 2 * x"),
    .Ok(.Binary(.Sub, .Num(1), .Binary(.Mul, .Num(2), .Name("x", 8), 6), 2)),
  )
}

test "a problem of the grammar has a position" {
  const cases: [string, int, string][] = [
    ["2 * (3 + 4", 10, "expected \")\""],
    ["2 +", 3, "expected a number, a name or \"(\""],
    ["2 3", 2, "expected an operator or the end"],
    ["max(1 2)", 6, "expected \",\" or \")\""],
  ]
  for (const [line, at, text] of cases) {
    assertEqual(parse(line), .Err({ at, text }))
  }
}
```

- `peek` takes `self` and `expression` takes `&self`. The signature says which methods move.
- A pattern can look two levels deep: `.Operator(.Sub)` is a minus sign, and
  `.Operator(op) if (...)` is an operator that is strong enough.
- `const op = match (...)` has an arm that returns. This is the way out of the loop, and
  below it `op` is a plain `Op`.
- The rule for `name =` looks at two tokens before it decides. Reading `tokens[1]` is safe:
  when the first token is a name, at least `.End` follows.

<!-- test: shell -->
```sh
canoa test --target ts
```

<!-- test: stdout -->
```text
ok stronger operators end up deeper in the tree
ok a problem of the grammar has a position
ok a line becomes tokens
ok a wrong character has a position
```

## Step 4: work out the value

**Goal:** variables, functions and a program that runs. The module `src/evaluate.cn`:

<!-- test: write src/evaluate.cn -->
```canoa
import { parseLine } from "./parse"
import { Op, Problem } from "./token"
import { Expr } from "./tree"

export enum Builtin: string { Sqrt = "sqrt", Abs = "abs", Min = "min", Max = "max" }

export fn apply(op: Op, a: float, b: float, at: int): Result<float, Problem> {
  if (b == 0 && (op == .Div || op == .Rem)) {
    return .Err({ at, text: "division by zero" })
  }
  const result = match (op) {
    .Add => a + b,
    .Sub => a - b,
    .Mul => a * b,
    .Div => a / b,
    .Rem => a % b,
    .Pow => a ** b,
  }
  return checked(result, at)
}

export fn call(builtin: Builtin, args: float[], at: int): Result<float, Problem> {
  const first = args.first() ?? return .Err({ at, text: `${builtin} needs a value` })
  if (args.length > 1 && builtin != .Min && builtin != .Max) {
    return .Err({ at, text: `${builtin} takes one value, not ${args.length}` })
  }
  const result = match (builtin) {
    .Sqrt => Math.sqrt(first),
    .Abs => Math.abs(first),
    .Min => args.reduce((a, b) => Math.min(a, b), first),
    .Max => args.reduce((a, b) => Math.max(a, b), first),
  }
  return checked(result, at)
}

fn checked(result: float, at: int): Result<float, Problem> {
  return result.isFinite() ? .Ok(result) : .Err({ at, text: "the result is not a finite number" })
}

export fn builtin(name: string, at: int): Result<Builtin, Problem> {
  return .Ok(Builtin.from(name) ?? return .Err({ at, text: `there is no function "${name}"` }))
}

export type Calculator = { names: Map<string, float> = Map() }

impl Calculator {
  // An assignment gives nothing to show.
  fn run(&self, line: string): Result<float?, Problem> {
    match (try parseLine(line)) {
      .Set(name, value) => {
        self.names.set(name, try self.value(value))
        return .Ok(null)
      }
      .Show(value) => {
        return .Ok(try self.value(value))
      }
    }
  }

  fn value(self, expr: Expr): Result<float, Problem> {
    return match (expr) {
      .Num(value) => .Ok(value),
      .Name(name, at) =>
        .Ok(self.names.get(name) ?? return .Err({ at, text: `"${name}" has no value` })),
      .Negate(inner) => .Ok(-try self.value(inner)),
      .Binary(op, left, right, at) => apply(op, try self.value(left), try self.value(right), at),
      .Call(name, args, at) => {
        const known = try builtin(name, at)
        let values: float[] = []
        for (const arg of args) {
          values.push(try self.value(arg))
        }
        return call(known, values, at)
      }
    }
  }
}

fn result(lines: string[]): Result<float?, Problem> {
  let calculator: Calculator = {}
  let last: Result<float?, Problem> = .Ok(null)
  for (const line of lines) {
    last = calculator.run(line)
  }
  return last
}

test "operators bind as in mathematics" {
  const cases: [string, float][] = [
    ["1 + 2 * 3", 7],
    ["(1 + 2) * 3", 9],
    ["10 - 4 - 3", 3],
    ["2 ^ 3 ^ 2", 512],
    ["-2 ^ 2", -4],
    ["-7 % 4", -3],
    ["2 * -3", -6],
    ["max(1, sqrt(16), 3)", 4],
  ]
  for (const [text, expected] of cases) {
    assertEqual(result([text]), .Ok(expected))
  }
}

test "names keep their values" {
  assertEqual(result(["a = 3", "b = a * 2", "a = 10", "a + b"]), .Ok(16))
}

test "a problem has the position of its cause" {
  assertEqual(result(["1 + x"]), .Err({ at: 4, text: "\"x\" has no value" }))
  assertEqual(result(["1 / (2 - 2)"]), .Err({ at: 2, text: "division by zero" }))
  assertEqual(result(["2 + sin(1)"]), .Err({ at: 4, text: "there is no function \"sin\"" }))
  assertEqual(result(["sqrt(1, 2)"]), .Err({ at: 0, text: "sqrt takes one value, not 2" }))
  assertEqual(result(["sqrt(0 - 1)"]), .Err({ at: 0, text: "the result is not a finite number" }))
}
```

- `value` has one arm for each kind of node, and nothing else. A new variant of `Expr` makes
  the compiler list every `match` that must learn it.
- `apply` and `call` know the arithmetic and nothing about trees. Steps 6 and 7 use them
  again, so all three ways to calculate agree.
- `value` reads the names and takes `self`; `run` may change them and takes `&self`.
- A division by zero of `float` values is not a trap in Canoa: it gives an infinity. A user
  of a calculator wants a message, so `apply` checks.
- `run` gives a `float?` in the `Result`: an assignment succeeds and has nothing to show.

The program in `src/main.cn` runs the lines, and stops at the first problem:

<!-- test: write src/main.cn -->
```canoa
import { Calculator } from "./evaluate"

export fn main(lines: string[]): int {
  let calculator: Calculator = {}
  for (const line of lines) {
    match (calculator.run(line)) {
      .Ok(value) => {
        if (value != null) {
          print(value)
        }
      }
      .Err(problem) => {
        print(problem.show(line))
        return 1
      }
    }
  }
  return 0
}
```

<!-- test: shell -->
```sh
canoa run -- "w = 3" "h = w + 1" "sqrt(w ^ 2 + h ^ 2)"
canoa run -- "2 * (3 + wide)" || echo "exit status $?"
canoa run -- "max(1, 2" || echo "exit status $?"
```

<!-- test: stdout -->
```text
5
2 * (3 + wide)
         ^ "wide" has no value
exit status 1
max(1, 2
        ^ expected "," or ")"
exit status 1
```

The caret comes for free, because each token kept its position from the start.

## Step 5: print a tree

**Goal:** the text of a tree, with the brackets that it needs and no others.

This is the parser backwards, and it uses the same numbers. A node goes into brackets when
the place where it stands asks for a stronger one. The module `src/print.cn`:

<!-- test: write src/print.cn -->
```canoa
import { negatePower, parse, power } from "./parse"
import { Expr } from "./tree"

// The text of a tree, with the brackets that it needs and no others.
export fn show(expr: Expr, floor: int = 0): string {
  return match (expr) {
    .Num(value) if (value < 0) => brackets(string(value), negatePower < floor),
    .Num(value) => string(value),
    .Name(name, _) => name,
    .Negate(inner) => brackets(`-${show(inner, negatePower)}`, negatePower < floor),
    .Binary(op, left, right, _) => {
      const own = power(op)
      const first = show(left, op == .Pow ? own + 1 : own)
      const second = show(right, op == .Pow ? own : own + 1)
      return brackets(`${first} ${op} ${second}`, own < floor)
    }
    .Call(name, args, _) => `${name}(${args.map((arg) => show(arg)).join(", ")})`,
  }
}

fn brackets(text: string, needed: bool): string {
  return needed ? `(${text})` : text
}

test "only the needed brackets are printed" {
  const cases: [string, string][] = [
    ["((1)+2)*3", "(1 + 2) * 3"],
    ["1+(2*3)", "1 + 2 * 3"],
    ["1-(2-3)", "1 - (2 - 3)"],
    ["(1-2)-3", "1 - 2 - 3"],
    ["2^(3^4)", "2 ^ 3 ^ 4"],
    ["(2^3)^4", "(2 ^ 3) ^ 4"],
    ["(-2)^2 - (-(2^2))", "(-2) ^ 2 - -2 ^ 2"],
    ["max( (a) ,-(b+1) )", "max(a, -(b + 1))"],
  ]
  for (const [text, expected] of cases) {
    const shown = show(parse(text).ok()!)
    assertEqual(shown, expected)
    assertEqual(show(parse(shown).ok()!), expected)
  }
}
```

A negative number is a case of its own. The lexer never makes one, but step 6 will, and
`(-2) ^ 2` must not become `-2 ^ 2`, which is `-4`.

The test checks each text twice: the printed text is right, and it is stable when it is read
and printed again. The second check finds many mistakes in a printer with no extra work.

<!-- test: shell -->
```sh
canoa test --target ts | grep brackets
```

<!-- test: stdout -->
```text
ok only the needed brackets are printed
```

## Step 6: fold constants

**Goal:** calculate what does not depend on a name, once, before the formula runs. This is
**constant folding**, and almost every compiler does it. The module `src/fold.cn`:

<!-- test: write src/fold.cn -->
```canoa
import { apply, Builtin, call } from "./evaluate"
import { parse } from "./parse"
import { show } from "./print"
import { Expr } from "./tree"

// The same tree, with each part that has no name worked out.
export fn fold(expr: Expr): Expr {
  return match (expr) {
    .Num(_) | .Name(_, _) => expr,
    .Negate(inner) => {
      const folded = fold(inner)
      return folded is .Num ? .Num(-folded.value) : .Negate(folded)
    }
    .Binary(op, left, right, at) => {
      const a = fold(left)
      const b = fold(right)
      const known = a is .Num && b is .Num ? apply(op, a.value, b.value, at).ok() : null
      return known != null ? .Num(known) : .Binary(op, a, b, at)
    }
    .Call(name, args, at) => {
      const folded = args.map(fold)
      let values: float[] = []
      for (const arg of folded) {
        if (arg is .Num) {
          values.push(arg.value)
        }
      }
      const builtin = Builtin.from(name)
      const known =
        builtin != null && values.length == args.length ? call(builtin, values, at).ok() : null
      return known != null ? .Num(known) : .Call(name, folded, at)
    }
  }
}

test "parts without names become numbers" {
  const cases: [string, string][] = [
    ["2 * 3 + 4", "10"],
    ["2 * 3 * x", "6 * x"],
    ["x * 2 * 3", "x * 2 * 3"],
    ["x ^ (1 + 1)", "x ^ 2"],
    ["max(1, 2) + max(x, 2 + 3)", "2 + max(x, 5)"],
    ["(1 - 3) ^ x", "(-2) ^ x"],
    ["1 / 0", "1 / 0"],
    ["sin(0)", "sin(0)"],
  ]
  for (const [text, expected] of cases) {
    assertEqual(show(fold(parse(text).ok()!)), expected)
  }
}
```

The children are folded first, so a number travels up as far as it can. Three cases in the
test are there on purpose:

- `1 / 0` stays as it is. The error must appear when the formula runs, with its position,
  and not in a pass that only makes things faster. `.ok()` turns the error into `null`, and
  the node is kept.
- `x * 2 * 3` is `(x * 2) * 3`, so there is nothing to fold. Changing it to `x * 6` is not
  safe: with `float` values, another order of the operations can give another last digit.
- `x * 0` is not in the list. It looks like 0, but `x` may have no value, and that error
  would disappear.

A pass that changes a program must keep its answers *and* its errors.

<!-- test: shell -->
```sh
canoa test --target ts | grep numbers
```

<!-- test: stdout -->
```text
ok parts without names become numbers
```

## Step 7: compile to a stack machine

**Goal:** translate a formula once and run it many times. This is the most advanced step.

The tree walk of step 4 visits every node again for each run, and it looks each name up in a
map. A **stack machine** has a flat list of instructions instead. Each one takes its
operands from the top of a stack and puts its result there:

```txt
a * x ^ 2 + 12        instruction     stack
                      load a          a
                      load x          a  x
                      push 2          a  x  2
                      apply ^         a  x^2
                      apply *         a*x^2
                      push 12         a*x^2  12
                      apply +         a*x^2+12
```

The operands come before their operator, so there are no brackets and no recursion left. The
Java virtual machine and WebAssembly work this way. The module `src/machine.cn`:

<!-- test: write src/machine.cn -->
```canoa
import { apply, Builtin, builtin, Calculator, call } from "./evaluate"
import { fold } from "./fold"
import { parse } from "./parse"
import { Op, Problem } from "./token"
import { Expr } from "./tree"

export enum Code {
  Push(value: float),
  Load(slot: int),
  Negate,
  Binary(op: Op, at: int),
  Call(builtin: Builtin, count: int, at: int),
}

export type Chunk = { code: Code[], slots: string[] }

// Translate a formula. Each name of `slots` gets the number of its place.
export fn compile(text: string, slots: string[]): Result<Chunk, Problem> {
  let code: Code[] = []
  try emit(fold(try parse(text)), slots, &code)
  return .Ok({ code, slots })
}

fn emit(expr: Expr, slots: string[], &code: Code[]): Result<void, Problem> {
  match (expr) {
    .Num(value) => code.push(.Push(value)),
    .Name(name, at) => {
      code.push(.Load(slots.indexOf(name) ?? return .Err({ at, text: `"${name}" is unknown` })))
    }
    .Negate(inner) => {
      try emit(inner, slots, &code)
      code.push(.Negate)
    }
    .Binary(op, left, right, at) => {
      try emit(left, slots, &code)
      try emit(right, slots, &code)
      code.push(.Binary(op, at))
    }
    .Call(name, args, at) => {
      const known = try builtin(name, at)
      for (const arg of args) {
        try emit(arg, slots, &code)
      }
      code.push(.Call(known, args.length, at))
    }
  }
  return .Ok()
}

impl Chunk {
  fn run(self, values: float[]): Result<float, Problem> {
    let stack: float[] = []
    for (const step of self.code) {
      match (step) {
        .Push(value) => stack.push(value),
        .Load(slot) => stack.push(values[slot]),
        .Negate => {
          stack.push(-stack.pop()!)
        }
        .Binary(op, at) => {
          const right = stack.pop()!
          const left = stack.pop()!
          stack.push(try apply(op, left, right, at))
        }
        .Call(builtin, count, at) => {
          const args = stack.splice(stack.length - count, count)
          stack.push(try call(builtin, args, at))
        }
      }
    }
    return .Ok(stack[0])
  }

  fn listing(self): string {
    return self.code
      .map(
        (step) =>
          match (step) {
            .Push(value) => `push ${value}`,
            .Load(slot) => `load ${self.slots[slot]}`,
            .Negate => "negate",
            .Binary(op, _) => `apply ${op}`,
            .Call(builtin, count, _) => `call ${builtin} ${count}`,
          },
      )
      .join("\n")
  }
}

test "the listing shows the steps" {
  const chunk = compile("a * x ^ 2 + 3 * 4", ["x", "a"]).ok()!
  assertEqual(chunk.listing().lines(), [
    "load a",
    "load x",
    "push 2",
    "apply ^",
    "apply *",
    "push 12",
    "apply +",
  ])
}

test "the machine and the tree agree" {
  const formulas = [
    "x",
    "-x ^ 2",
    "x - (3 - x) - 1",
    "max(x, 2, -x) % 3",
    "1 / x",
    "sqrt(x)",
    "2 ^ 0.5 * abs(x)",
  ]
  for (const formula of formulas) {
    const chunk = compile(formula, ["x"]).ok()!
    for (const x of -3..=3) {
      const calculator: Calculator = { names: Map([["x", float(x)]]) }
      assertEqual(chunk.run([x]), calculator.value(parse(formula).ok()!))
    }
  }
}

test "an unknown name is found before the run" {
  assertEqual(compile("x + z", ["x", "y"]), .Err({ at: 4, text: "\"z\" is unknown" }))
}
```

- `emit` walks the tree one last time: first the operands, then the operator. It writes into
  `&code`, one list for the whole formula.
- A name becomes a number at compile time. At run time, `load` is an index and no search,
  and an unknown name is an error before anything runs.
- `stack.pop()!` says that the stack cannot be empty here. If it is, `emit` has a bug, and a
  [trap](13-errors.md#traps) is the right answer. A mistake of the *user* never traps.
- `splice` takes the arguments of a call off the stack in one step, in their order.

The second test is the important one. Two ways to calculate the same thing check each other,
errors and positions included: `1 / x` at 0 and `sqrt(x)` at -1 must fail in the same way.

<!-- test: shell -->
```sh
canoa test --target ts
```

<!-- test: stdout -->
```text
ok operators bind as in mathematics
ok names keep their values
ok a problem has the position of its cause
ok parts without names become numbers
ok the listing shows the steps
ok the machine and the tree agree
ok an unknown name is found before the run
ok stronger operators end up deeper in the tree
ok a problem of the grammar has a position
ok only the needed brackets are printed
ok a line becomes tokens
ok a wrong character has a position
```

Is the machine faster? Measure before you believe it. A million rounds of a formula with
nine operations, with `canoa run --release`, gave this picture on one computer: about three
times as fast as the tree on Rust and Swift, a little faster on Kotlin, and no gain on
TypeScript.

## Step 8: use the machine

**Goal:** draw a function in the terminal, which runs one formula for many values of `x`.
The module `src/plot.cn`:

<!-- test: write src/plot.cn -->
```canoa
import { compile } from "./machine"
import { Problem } from "./token"

// One row for each x from -5 to 5.
export fn plot(formula: string): Result<string[], Problem> {
  const chunk = try compile(formula, ["x"])
  let rows: string[] = []
  for (const x of -5..=5) {
    const bar = match (chunk.run([x])) {
      .Ok(y) if (y >= 0 && y <= 60) => "#".repeat(Math.round(y)),
      .Ok(y) => `(${y})`,
      .Err(problem) => `(${problem.text})`,
    }
    rows.push(`${string(x).padStart(3)} ${bar}`.trimEnd())
  }
  return .Ok(rows)
}
```

`plot` returns its rows and does not print them, so it can have a test. `src/main.cn`
chooses between the two uses:

<!-- test: write src/main.cn -->
```canoa
import { Calculator } from "./evaluate"
import { plot } from "./plot"

fn calculate(lines: string[]): int {
  let calculator: Calculator = {}
  for (const line of lines) {
    match (calculator.run(line)) {
      .Ok(value) => {
        if (value != null) {
          print(value)
        }
      }
      .Err(problem) => {
        print(problem.show(line))
        return 1
      }
    }
  }
  return 0
}

export fn main(args: string[]): int {
  if (args.first() != "plot") {
    return calculate(args)
  }
  const formula = args.slice(1).join(" ")
  match (plot(formula)) {
    .Ok(rows) => {
      print(rows.join("\n"))
      return 0
    }
    .Err(problem) => {
      print(problem.show(formula))
      return 1
    }
  }
}
```

<!-- test: shell -->
```sh
canoa run -- plot "x ^ 2 - 1"
canoa run -- plot "24 / (x + 1)"
canoa run -- plot "2 * y" || echo "exit status $?"
```

<!-- test: stdout -->
```text
 -5 ########################
 -4 ###############
 -3 ########
 -2 ###
 -1
  0 (-1)
  1
  2 ###
  3 ########
  4 ###############
  5 ########################
 -5 (-6)
 -4 (-8)
 -3 (-12)
 -2 (-24)
 -1 (division by zero)
  0 ########################
  1 ############
  2 ########
  3 ######
  4 #####
  5 ####
2 * y
    ^ "y" is unknown
exit status 1
```

## Step 9: four targets

**Goal:** the same answers everywhere. With no `--target`, `canoa test` builds and runs the
tests on every target of `canoa.json`, and compares the results:

<!-- test: shell -->
```sh
canoa fmt --check
canoa test
```

<!-- test: stdout -->
```text
ok operators bind as in mathematics
ok names keep their values
ok a problem has the position of its cause
ok parts without names become numbers
ok the listing shows the steps
ok the machine and the tree agree
ok an unknown name is found before the run
ok stronger operators end up deeper in the tree
ok a problem of the grammar has a position
ok only the needed brackets are printed
ok a line becomes tokens
ok a wrong character has a position
```

One line stands for four runs. If Kotlin printed another digit than Swift, the test would
fail and say so. This holds for `+`, `-`, `*`, `/` and `sqrt`, which are exact on every
target. `^` is the exception: when a power has no exact result, as `2 ^ 0.5`, the last digit
may differ from target to target.


## What you built

| Module | Holds | Uses |
| --- | --- | --- |
| `token.cn` | `Problem`, `Op`, `Token`, `lex` | nothing |
| `tree.cn` | `Expr`, `Line` | `token` |
| `parse.cn` | the grammar and the strengths | `token`, `tree` |
| `evaluate.cn` | the arithmetic, `Calculator` | `parse` |
| `print.cn` | `show` | `parse` |
| `fold.cn` | `fold` | `evaluate` |
| `machine.cn` | `Code`, `compile`, `Chunk` | `evaluate`, `fold` |
| `plot.cn`, `main.cn` | the program | all |

The tree is in the middle. Everything that makes a tree and everything that uses one can
change alone. That is why step 5 to step 7 did not touch the parser.

## Go further

1. **Derivatives.** Write `derive(expr, name)`, which gives the tree of the derivative.
   Solved below.
2. **Functions of the user.** Let `area(w, h) = w * h` define a function. Solved below.
3. **Constants.** Give `Calculator` the names `pi` and `e` at the start, and refuse to
   assign to them. Which position does the problem get?
4. **A choice.** Add `<`, `>` and `if(condition, a, b)`, where only one of `a` and `b` is
   calculated. The machine then needs the instructions `jump` and `jumpIfZero`.
5. **Numbers with an exponent.** Let `lex` read `1.5e3` and `1e+21`. Very large and very
   small numbers are printed in this form, and today the parser cannot read them back.
6. **A limit.** Thousands of nested brackets need thousands of nested calls, and the program
   ends when the stack of the target is full. Count the depth in the parser, and return a
   `Problem` at 200.
7. **Did you mean?** For an unknown function, find the closest name of `Builtin.all` and put
   it in the message.

<details>
<summary>Answer to 1: derivatives</summary>

The rules of the school book, one arm for each. The small functions `plus`, `minus` and
`times` leave out what adds nothing, and `fold` does the rest. The module `src/derive.cn`:

<!-- test: write src/derive.cn -->
```canoa
import { fold } from "./fold"
import { parse } from "./parse"
import { show } from "./print"
import { Problem } from "./token"
import { Expr } from "./tree"

export fn derive(expr: Expr, name: string): Result<Expr, Problem> {
  return match (expr) {
    .Num(_) => .Ok(.Num(0)),
    .Name(found, _) => .Ok(.Num(found == name ? 1 : 0)),
    .Negate(inner) => .Ok(minus(.Num(0), try derive(inner, name))),
    .Binary(.Add, a, b, _) => .Ok(plus(try derive(a, name), try derive(b, name))),
    .Binary(.Sub, a, b, _) => .Ok(minus(try derive(a, name), try derive(b, name))),
    .Binary(.Mul, a, b, _) =>
      .Ok(plus(times(try derive(a, name), b), times(a, try derive(b, name)))),
    .Binary(.Pow, base, .Num(n), at) => {
      const lower: Expr = n == 2 ? base : .Binary(.Pow, base, .Num(n - 1), at)
      return .Ok(times(times(.Num(n), lower), try derive(base, name)))
    }
    .Binary(_, _, _, at) | .Call(_, _, at) => .Err({ at, text: "no rule for this" }),
  }
}

fn plus(a: Expr, b: Expr): Expr {
  if (isNumber(a, 0)) {
    return b
  }
  return isNumber(b, 0) ? a : .Binary(.Add, a, b, 0)
}

fn minus(a: Expr, b: Expr): Expr {
  if (isNumber(b, 0)) {
    return a
  }
  return isNumber(a, 0) ? .Negate(b) : .Binary(.Sub, a, b, 0)
}

fn times(a: Expr, b: Expr): Expr {
  if (isNumber(a, 0) || isNumber(b, 1)) {
    return a
  }
  return isNumber(b, 0) || isNumber(a, 1) ? b : .Binary(.Mul, a, b, 0)
}

fn isNumber(expr: Expr, value: float): bool {
  return expr is .Num && expr.value == value
}

test "derivatives" {
  const cases: [string, string][] = [
    ["5", "0"],
    ["3 * x + 2", "3"],
    ["x ^ 2", "2 * x"],
    ["-x ^ 3 + a * x", "-(3 * x ^ 2) + a"],
    ["(x + 1) * (x - 1)", "x - 1 + (x + 1)"],
    ["(2 * x + 1) ^ 2", "2 * (2 * x + 1) * 2"],
  ]
  for (const [text, expected] of cases) {
    assertEqual(derive(parse(text).ok()!, "x").map((d) => show(fold(d))), .Ok(expected))
  }
  assertEqual(derive(parse("1 + sqrt(x)").ok()!, "x"), .Err({ at: 4, text: "no rule for this" }))
}
```

Here `times` does drop an `x * 0`. That is fine: this 0 comes from a rule and not from the
user, and the original formula is still there to report its errors.

</details>

<details>
<summary>Answer to 2: functions of the user</summary>

No other module has to change. A definition is parsed with the parser that exists: the left
side looks like a call. Before a formula runs, `expand` replaces each call by the body of
the function, with the arguments in the place of the parameters. The module
`src/functions.cn`:

<!-- test: write src/functions.cn -->
```canoa
import { Calculator } from "./evaluate"
import { parse } from "./parse"
import { show } from "./print"
import { Problem } from "./token"
import { Expr } from "./tree"

export type Definition = { params: string[], body: Expr }

export type Functions = { known: Map<string, Definition> = Map() }

impl Functions {
  // Take a definition such as `area(w, h) = w * h`.
  fn define(&self, text: string): Result<void, Problem> {
    const [head, body] =
      text.splitOnce("=") ?? return .Err({ at: text.count(), text: "expected \"=\"" })
    match (try parse(head)) {
      .Call(name, args, at) => {
        let params: string[] = []
        for (const arg of args) {
          match (arg) {
            .Name(param, _) => params.push(param),
            _ => {
              return .Err({ at, text: "a parameter is a name" })
            }
          }
        }
        // The spaces keep each position of the body as it is in the whole line.
        const tree = try parse(" ".repeat(head.count() + 1) + body)
        self.known.set(name, { params, body: self.expand(tree) })
        return .Ok()
      }
      _ => {
        return .Err({ at: 0, text: "expected name(parameters)" })
      }
    }
  }

  // Replace each call of a defined function by its body.
  fn expand(self, expr: Expr): Expr {
    return match (expr) {
      .Num(_) | .Name(_, _) => expr,
      .Negate(inner) => .Negate(self.expand(inner)),
      .Binary(op, left, right, at) => .Binary(op, self.expand(left), self.expand(right), at),
      .Call(name, args, at) => {
        const values = args.map((arg) => self.expand(arg))
        const found = self.known.get(name)
        if (found == null || found.params.length != args.length) {
          return .Call(name, values, at)
        }
        return substitute(found.body, found.params, values)
      }
    }
  }
}

fn substitute(expr: Expr, params: string[], values: Expr[]): Expr {
  return match (expr) {
    .Num(_) => expr,
    .Name(name, _) => {
      const i = params.indexOf(name) ?? return expr
      return values[i]
    }
    .Negate(inner) => .Negate(substitute(inner, params, values)),
    .Binary(op, left, right, at) =>
      .Binary(op, substitute(left, params, values), substitute(right, params, values), at),
    .Call(name, args, at) => .Call(name, args.map((arg) => substitute(arg, params, values)), at),
  }
}

test "a defined function is replaced by its body" {
  let functions: Functions = {}
  assertEqual(functions.define("square(x) = x * x"), .Ok())
  assertEqual(functions.define("length(a, b) = sqrt(square(a) + square(b))"), .Ok())
  const tree = functions.expand(parse("length(3, y + 1)").ok()!)
  assertEqual(show(tree), "sqrt(3 * 3 + (y + 1) * (y + 1))")
  const calculator: Calculator = { names: Map([["y", 3.0]]) }
  assertEqual(calculator.value(tree), .Ok(5))
}

test "a wrong definition has a position" {
  let functions: Functions = {}
  assertEqual(
    functions.define("f(x) = 2 *"),
    .Err({ at: 10, text: "expected a number, a name or \"(\"" }),
  )
  assertEqual(functions.define("f(2) = 2"), .Err({ at: 0, text: "a parameter is a name" }))
  assertEqual(functions.known.size, 0)
}
```

The body is expanded when it is defined, so a function can use only the functions before it.
A function that calls itself finds no definition and ends as `there is no function "f"`.
That is a feature here: with no `if`, such a function could never stop.

The price is that an argument used twice is calculated twice. A machine with a `call` for
code, and not only for the built-in functions, avoids this.

<!-- test: shell -->
```sh
canoa test --target ts | grep -E "deriv|defin"
```

<!-- test: stdout -->
```text
ok derivatives
ok a defined function is replaced by its body
ok a wrong definition has a position
```

</details>

---

[Previous: Cookbook](29-cookbook.md) · [Contents](README.md) · [Next: Project: an inventory](31-project-inventory.md)
