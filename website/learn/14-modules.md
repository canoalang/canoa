# 14. Modules and packages

Each `.cn` file is a module. A module chooses what others may use. A package is a folder of
modules with a `canoa.json`.

## Contents

- [Export and import](#export-and-import)
- [Forms of import](#forms-of-import)
- [Private by default](#private-by-default)
- [Folders](#folders)
- [Re-export](#re-export)
- [Module state](#module-state)
- [Import cycles](#import-cycles)
- [How to split a program](#how-to-split-a-program)
- [Packages](#packages)
- [export or public?](#export-or-public)
- [Unused and unknown names](#unused-and-unknown-names)
- [Exercises](#exercises)

## Export and import

The module `src/todo.cn`:

<!-- test: file todo.cn -->
```canoa
export type Todo = { id: int, title: string, done: bool = false }

export fn label(todo: Todo): string {
  return `${mark(todo)} ${todo.title}`
}

fn mark(todo: Todo): string {
  return todo.done ? "[x]" : "[ ]"
}
```

The module `src/main.cn` uses it:

<!-- test: run -->
```canoa
import { label, Todo } from "./todo"

export fn main() {
  const todo: Todo = { id: 1, title: "write the spec" }
  print(label(todo))
  print(label({ ...todo, done: true }))
}
```

```text
[ ] write the spec
[x] write the spec
```

- A path to a module of the same package starts with `./` or `../`. It has no extension.
- Types and functions are imported the same way.
- A type brings its methods along: import `Todo`, and every method of `impl Todo` is there.
- A module holds declarations only. A statement such as `print("hi")` at the top level is an
  error; it goes in a function.

## Forms of import

<!-- test: run -->
```canoa
import * as json from "std:json"
import { label as describe, Todo } from "./todo"
import * as todos from "./todo"

export fn main() {
  const todo: Todo = { id: 1, title: "pack" }
  print(describe(todo))
  print(todos.label(todo))
  print(json.encode(todo))
}
```

```text
[ ] pack
[ ] pack
{"id":1,"title":"pack","done":false}
```

| Form | Use |
| --- | --- |
| `import { a, b } from "./x"` | the names that you need |
| `import { a as c } from "./x"` | a name that you already have |
| `import * as x from "./x"` | all exports, behind a prefix |
| `import * as json from "std:json"` | the standard library, always with a prefix |
| `import { a } from "shared/x"` | a module of another package |
| `import { z } from "ts:zod"` | a TypeScript library, [chapter 25](25-typescript-libraries.md) |

There is no `export default`.

## Private by default

A name without `export` is private to its file. Using it from another module is an error:

<!-- test: error CN2203 -->
```canoa
import { mark, Todo } from "./todo"

export fn main() {
  const todo: Todo = { id: 1, title: "pack" }
  print(mark(todo))
}
```

Export only what others need. Everything private can change without asking anyone.

## Folders

Folders group modules, and the path says where each one is. From `src/ui/list.cn`:

```txt
src/
  main.cn
  store.cn
  ui/
    list.cn      import { Store } from "../store"
    row.cn       import { row } from "./row"      (from list.cn)
```

A folder has no meaning of its own: there is no index file that is picked up by itself.

## Re-export

A module can pass on names from others. A re-export keeps the name. This gives a package one
front door:

<!-- test: file shapes.cn -->
```canoa
export type Circle = { radius: float }

export type Square = { side: float }

export fn circleArea(circle: Circle): float {
  return Math.PI * circle.radius ** 2
}
```

<!-- test: file geometry.cn -->
```canoa
export { Circle, circleArea } from "./shapes"

export const unit = 1.0
```

<!-- test: run -->
```canoa
import { Circle, circleArea, unit } from "./geometry"

export fn main() {
  const circle: Circle = { radius: unit }
  print(circleArea(circle).toFixed(3))
}
```

```text
3.142
```

## Module state

A top-level `const` or `let` belongs to the module. It gets its value the first time
something uses it, not when the module is imported. So an import never does work, and the
order of the imports does not matter.

<!-- test: file counter.cn -->
```canoa
let count = 0

const started = start()

fn start(): string {
  print("starting the counter")
  return "ready"
}

export fn next(): int {
  count += 1
  return count
}

export fn state(): string {
  return started
}
```

<!-- test: run -->
```canoa
import { next, state } from "./counter"

export fn main() {
  print("main begins")
  print(next())
  print(next())
  print(state())
  print(state())
}
```

```text
main begins
1
2
starting the counter
ready
ready
```

With `export let`, every module that imports the variable can read it and assign to it. Offer a
function instead, as `next` does; the module then decides which changes are possible.

[Chapter 21](21-state-and-closures.md) says when module state is a good idea.

## Import cycles

Two modules may import each other. This works, because an import runs nothing. A small
project with such a pair:

<!-- test: shell -->
```sh
mkdir -p parity/src
cd parity
```

<!-- test: write canoa.json -->
```json
{
  "name": "parity",
  "src": "src",
  "main": "main.cn",
  "targets": { "ts": { "platform": "node" } }
}
```

<!-- test: write src/even.cn -->
```canoa
import { isOdd } from "./odd"

export fn isEven(n: int): bool {
  return n == 0 || isOdd(n - 1)
}
```

<!-- test: write src/odd.cn -->
```canoa
import { isEven } from "./even"

export fn isOdd(n: int): bool {
  return n != 0 && isEven(n - 1)
}
```

<!-- test: write src/main.cn -->
```canoa
import { isEven } from "./even"

export fn main() {
  print([isEven(10), isEven(7)])
}
```

<!-- test: shell -->
```sh
canoa run
cd ..
```

<!-- test: stdout -->
```text
[true, false]
```

Often the better answer is a third module that holds what both need.

## How to split a program

Start with one file. Split it when a part has a name of its own. A shape that works for many
programs:

| Module | Holds |
| --- | --- |
| `model.cn` | the types and their methods, with no input or output |
| `rules.cn`, `parse.cn`, ... | functions from values to values, with their tests |
| `main.cn` | reads the input, calls the rest, prints |

The modules without input and output are the easy ones to test and to use on every target.
[Chapter 31](31-project-inventory.md) builds a program this way.

## Packages

A package is a folder with a `canoa.json`. To use the code of one package in another, name
its folder in `dependencies`. Here `shared` is used by `app`:

<!-- test: shell -->
```sh
mkdir -p shop/shared/src shop/app/src
```

<!-- test: write shop/shared/canoa.json -->
```json
{
  "name": "shared",
  "src": "src",
  "targets": { "ts": { "platform": "node" }, "rust": {} }
}
```

<!-- test: write shop/shared/src/money.cn -->
```canoa
export fn price(cents: int): string {
  return `$${(cents / 100).toFixed(2)}`
}
```

<!-- test: write shop/app/canoa.json -->
```json
{
  "name": "app",
  "src": "src",
  "main": "main.cn",
  "dependencies": { "shared": "../shared" },
  "targets": { "ts": { "platform": "node" }, "rust": {} }
}
```

<!-- test: write shop/app/src/main.cn -->
```canoa
import { price } from "shared/money"

export fn main() {
  print(price(1999))
}
```

<!-- test: shell -->
```sh
cd shop/app
canoa run --target ts
```

<!-- test: stdout -->
```text
$19.99
```

- The import path is the name of the package and the path of the module in its `src`.
- A dependency must support every target of the package that uses it.
- Both packages are source code: a change in `shared` is part of the next build of `app`.
- The dependency is a folder. In a repository with several packages, that is all you need.
- A package from the npm registry is a folder too. `canoa add words` installs the npm package
  `words`, and writes `"words": "./node_modules/words"` into your `canoa.json`
  ([chapter 28](28-toolchain.md#install-packages)). To share your own package, publish its folder
  to npm: the `canoa.json` with a `name`, and the sources.

[The examples of the repository](../../examples/README.md) have a web page, a server, a Swift
package and a Kotlin project that share one package.

## export or public?

`export` is for Canoa code: other modules, and other packages. `public` is `export` and also
makes the name part of the native API, for TypeScript, Rust, Swift and Kotlin code that calls
your package:

```canoa
public fn greet(name: string): string {
  return `Hello, ${name}!`
}
```

A program needs no `public`. A library for native apps does, and
[chapter 26](26-canoa-in-native-apps.md) shows it from the other side.

## Unused and unknown names

An import that nothing uses is a warning, and `canoa fix` removes it:

<!-- test: warning CN9005 -->
```canoa
import { label, Todo } from "./todo"

export fn title(todo: Todo): string {
  return todo.title
}
```

A name that does not exist is an error with a suggestion when one is close:

<!-- test: error CN2203 -->
```canoa
import { labl } from "./todo"

export fn show(): string {
  return labl({ id: 1, title: "a" })
}
```

## Exercises

1. Move `price` and a new type `Item = { name: string, cents: int }` to `src/item.cn`, and use
   both from `src/main.cn`.
2. Give the module `counter.cn` a function `reset()`, and explain why `main.cn` cannot write
   `count = 0` itself.

<details>
<summary>Answers</summary>

<!-- test: file item.cn -->
```canoa
export type Item = { name: string, cents: int }

export fn price(item: Item): string {
  return `$${(item.cents / 100).toFixed(2)}`
}
```

<!-- test: run -->
```canoa
import { Item, price } from "./item"

export fn main() {
  const item: Item = { name: "rope", cents: 1250 }
  print(`${item.name} costs ${price(item)}`)
}
```

```text
rope costs $12.50
```

`count` is private to `counter.cn`, so another module cannot name it. With `export let count`,
any module could import it and assign to it, and the counter could then go back.

</details>

---

[Previous: Errors](13-errors.md) · [Contents](README.md) · [Next: Testing](15-testing.md)
