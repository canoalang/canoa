# 25. TypeScript libraries

On the TypeScript target, a Canoa program can use everything that a TypeScript program can: npm
packages, the modules of Node, the objects of a browser. You import them with the prefix `ts:` and
call them from Canoa code. No binding file and no generated wrapper is needed.

The two languages do not have the same types, so there is one rule to learn: a value from a
library stays a TypeScript value until you write a Canoa type for it. This chapter shows that
rule, what is checked and what is not, and how to use a library in a program that also runs on
the other targets.

## Contents

- [The import forms](#the-import-forms)
- [A package to try](#a-package-to-try)
- [Foreign values](#foreign-values)
- [Give it a type](#give-it-a-type)
- [How types map](#how-types-map)
- [What is checked](#what-is-checked)
- [Let tsc check the calls](#let-tsc-check-the-calls)
- [Values of type any](#values-of-type-any)
- [Classes and objects](#classes-and-objects)
- [Callbacks](#callbacks)
- [Promises and errors](#promises-and-errors)
- [Global names](#global-names)
- [Library types in a signature](#library-types-in-a-signature)
- [A helper file in TypeScript](#a-helper-file-in-typescript)
- [One module for all targets](#one-module-for-all-targets)
- [Update a package](#update-a-package)
- [What it costs](#what-it-costs)
- [Not in 0.1](#not-in-01)
- [Reference](#reference)
- [Exercises](#exercises)

## The import forms

| Canoa | The TypeScript that comes out |
| --- | --- |
| `import { slug } from "ts:tiny-slug"` | `import { slug } from "tiny-slug"` |
| `import { slug as toSlug } from "ts:tiny-slug"` | `import { slug as toSlug } from "tiny-slug"` |
| `import os from "ts:node:os"` | `import os from "node:os"` |
| `import * as path from "ts:node:path"` | `import * as path from "node:path"` |
| `import { format } from "ts:./format.ts"` | `import { format } from "./format.ts"` |
| `import { document } from "ts:global"` | nothing: `document` is there already |

The text after `ts:` is the name that you would write in TypeScript. `import type` does not exist:
the compiler sees which names are used only as types.

A `ts:` name exists only on the target `ts`. In a project with one target you use it anywhere. In a
project with more targets the code that uses it stands inside `#if (ts)`:

<!-- test: error CN4402 -->
```canoa
import { basename } from "ts:node:path"

export fn main() {
  const name: string = basename("/notes/today.txt")
  print(name)
}
```

[One module for all targets](#one-module-for-all-targets) comes back to this. Until then the
examples belong to a project with the target `ts` alone.

## A package to try

The examples use a small package that makes the last part of a web address from a title. You do not
need the network for it: write the files yourself, in the place where `npm install` puts a package.

<!-- test: shell -->
```sh
mkdir posts && cd posts
```

<!-- test: write canoa.json -->
```json
{
  "name": "posts",
  "src": "src",
  "main": "main.cn",
  "targets": {
    "ts": { "platform": "node" }
  }
}
```

<!-- test: write node_modules/tiny-slug/package.json -->
```json
{
  "name": "tiny-slug",
  "version": "1.0.0",
  "type": "module",
  "exports": { ".": { "types": "./index.d.ts", "default": "./index.js" } }
}
```

As most packages, it has JavaScript code and a file with the types:

<!-- test: write node_modules/tiny-slug/index.d.ts -->
```ts
export interface Options { separator?: string; limit?: number }
export interface Part { text: string; start: number; note?: string | null }
export interface Draft { title: string; tags: string[]; views?: number }

export function slug(text: string, options?: Options): string;
export function parts(text: string): Part[];
export function average(text: string): number;
export function load(name: string): Promise<{ name: string; words: number }>;
export function parse(text: string): any;

export class Slugger {
  constructor(options?: Options);
  readonly count: number;
  next(text: string): string;
  on(event: "clash", listener: (text: string, times: number) => void): void;
}
```

<!-- test: write node_modules/tiny-slug/index.js -->
```js
export function slug(text, { separator = "-", limit = 100 } = {}) {
  const words = text.toLowerCase().split(/[^a-z0-9]+/).filter(Boolean);
  return words.join(separator).slice(0, limit);
}

export function parts(text) {
  const note = (start) => (start === 0 ? "first" : null);
  return [...text.matchAll(/\S+/g)].map((m) => ({ text: m[0], start: m.index, note: note(m.index) }));
}

export function average(text) {
  const all = parts(text);
  return all.reduce((sum, part) => sum + part.text.length, 0) / all.length;
}

export async function load(name) {
  if (name === "") throw new Error("a name is needed");
  return { name, words: name.split(" ").length };
}

export const parse = JSON.parse;

export class Slugger {
  #seen = new Map();
  #listeners = [];
  #options;

  constructor(options) {
    this.#options = options;
  }

  get count() {
    return this.#seen.size;
  }

  on(event, listener) {
    this.#listeners.push(listener);
  }

  next(text) {
    const base = slug(text, this.#options);
    const times = this.#seen.get(base) ?? 0;
    this.#seen.set(base, times + 1);
    if (times === 0) return base;
    for (const listener of this.#listeners) listener(base, times);
    return `${base}-${times}`;
  }
}
```

A first program:

<!-- test: write src/main.cn -->
```canoa
import { slug } from "ts:tiny-slug"

export fn main() {
  const short: string = slug("Hello, big World of Canoa", { limit: 15 })
  print(short)
}
```

<!-- test: shell -->
```sh
canoa run
```

<!-- test: stdout -->
```text
hello-big-world
```

The call looks as in TypeScript. `{ limit: 15 }` is a plain JavaScript object, not a Canoa record,
because it is an argument of a library function.

## Foreign values

A name from a `ts:` import, and all that you get from it, is a **foreign value**. Canoa does not
read `.d.ts` files, so it does not know the type. It passes your operation to TypeScript as you
wrote it. These work on a foreign value:

| Operation | Example |
| --- | --- |
| read a member | `item.name`, `item?.name`, `items[0]` |
| call | `slug("a")`, `item.close()` |
| make an object | `new Slugger()` |
| set a member | `input.value = ""` |
| wait | `await load("a")` |
| test for absence | `item == null`, `item != null`, `item!` |
| use as a condition | `if (result.success)`: true only for the value `true` |

Everything that depends on the type is refused, since Canoa has different code for each type:

<!-- test: write src/main.cn -->
```canoa
import { Slugger, parts } from "ts:tiny-slug"

export fn main() {
  const slugger = new Slugger()
  print(slugger.count + 1)
  for (const part of parts("two words")) {
    print("a part")
  }
}
```

<!-- test: shell -->
```sh
canoa run 2>&1 || echo "exit $?"
```

<!-- test: stdout -->
```text
error[CN4301]: `slugger.count` is a TypeScript value with no Canoa type. Give it one first: `const count: string = slugger.count`.
 --> src/main.cn:5:9
  |
5 |   print(slugger.count + 1)
  |         ^^^^^^^^^^^^^

error[CN4301]: `parts("two words")` is a TypeScript value with no Canoa type. Give it one first: `const value: string = parts("two words")`.
 --> src/main.cn:6:22
  |
6 |   for (const part of parts("two words")) {
  |                      ^^^^^^^^^^^^^^^^^^

2 errors, 0 warnings
exit 1
```

The same error comes for `==` with a value, `<`, a template, `print`, `match`, `??`, `try` and a
pattern such as `const { count } = slugger`. The message shows the way out, with `string` as a
guess: write the type that you know from the documentation of the library.

## Give it a type

A foreign value becomes a Canoa value where a Canoa type is written. After that it is a normal
value with all operations:

<!-- test: write src/main.cn -->
```canoa
import { Slugger, average, parts, slug } from "ts:tiny-slug"

type Part = { text: string, start: int, note?: string }

type Post = { title: string, slug: string }

fn slugOf(title: string): string {
  return slug(title)
}

export fn main() {
  const found: Part[] = parts("two words")
  for (const part of found) {
    print(`${part.start} ${part.text} ${part.note ?? "no note"}`)
  }
  const post: Post = { title: "My Post", slug: slug("My Post") }
  print(post)
  print(slugOf("A & B"))
  const mean: float = average("one three")
  print(mean)
  const count: int = new Slugger().count
  print(count + 1)
}
```

<!-- test: shell -->
```sh
canoa run
```

<!-- test: stdout -->
```text
0 two first
4 words no note
{ title: "My Post", slug: "my-post" }
a-b
4
1
```

These places have a written type, so a foreign value may stand there:

- a `const` or `let` with a type, and an assignment to such a `let`;
- the value of `return` in a function;
- an argument of a Canoa function;
- a field of a record of a known type, an element of an array of a known type;
- an index of an array.

`.Ok(slug("a"))` is not such a place in 0.1. Give the value a name with a type first.

**The conversion makes a copy.** `found` is a new array of new records. When the library changes its
own array later, `found` stays as it is, and the other way round. The library may also give more
fields than your type has: they are left out. So declare only what you need.

## How types map

| TypeScript value | Canoa type to write |
| --- | --- |
| `string`, `boolean` | `string`, `bool` |
| `number` | `float`, or `int` when it is always whole |
| `bigint` | `i64` or `u64` |
| `T \| undefined`, `T \| null`, an optional field | `T?`, a field `name?: T` |
| `T[]`, `readonly T[]` | `T[]` |
| `Map<K, V>`, `Set<T>` | `Map<K, V>`, `Set<T>` |
| `[A, B]` | the tuple `[A, B]` |
| `Uint8Array`, `Buffer` | `Bytes` |
| an object with fields | a record with the fields that you need |
| `(a: A) => R` | `(a: A) => R` |
| `{ [key: string]: T }` | no direct form: `Object.entries` in a [helper file](#a-helper-file-in-typescript) |
| a union such as `"a" \| "b"` | `string`, then your own enum |
| `Date`, a class with methods | keep it foreign, or an [`extern type`](#library-types-in-a-signature) |
| `any`, `unknown` | see [Values of type any](#values-of-type-any) |

In the other direction, a Canoa value is passed as the type in
[How values look on the other side](24-calling-native-code.md#how-values-look-on-the-other-side):
a record is an object, `T?` is the value or `undefined`, an array is an array. The library gets a
copy, unless your program does not use the value again. So a library cannot change a value behind
your back.

## What is checked

Two different things look at a foreign value.

**At run time**, a value that becomes an `int` must be whole and in range. The mean length of the
words "one three" is 4. For "one four" it is 3.5:

<!-- test: write src/main.cn -->
```canoa
import { average } from "ts:tiny-slug"

fn meanLength(text: string): int {
  return average(text)
}

export fn main() {
  print(meanLength("one three"))
  print(meanLength("one four"))
}
```

<!-- test: shell -->
```sh
canoa run 2>&1 || echo "exit $?"
```

<!-- test: stdout -->
```text
0 errors, 0 warnings
4
canoa: trap: conversion out of range
exit 70
```

The right type here is `float`. `int` is for counts, positions and ids.

**When you check the project**, the TypeScript compiler `tsc` compares your types with the types of
the library. This is the next section, and it is the important part: nothing else finds a wrong
`string` or a method that does not exist.

## Let tsc check the calls

Canoa itself does not know whether `slugger.nxt` exists. When your project has the package
`typescript`, `canoa check` runs its `tsc` on the generated code and shows the errors at your Canoa
lines. Projects made with `canoa new --template web` have it. Add it to any other project:

```sh
npm install --save-dev typescript @types/node
```

With this program:

```canoa
#if (ts) {
  import { Slugger, slug } from "ts:tiny-slug"

  export fn show() {
    const slugger = new Slugger()
    const a: string = slugger.nxt("My Post")
    const n: string = slugger.count
    const b: string = slug("a", { limits: 3 })
    print(`${a} ${n} ${b}`)
  }
}
```

`canoa check` reports three errors (shortened here):

```txt
error[CN4601]: TS2551: Property 'nxt' does not exist on type 'Slugger'. Did you mean 'next'?
error[CN4601]: TS2322: Type 'number' is not assignable to type 'string'.
error[CN4601]: TS2561: Object literal may only specify known properties, but 'limits' does not
               exist in type 'Options'. Did you mean to write 'limit'?
```

Without the package you get one warning, [CN5202](../errors/CN5202.md): "TypeScript target code was
not checked". Take it seriously. The program still runs, and `n` above then holds a number in a
`string`.

Things to know about this check:

- `canoa run` and `canoa test` do not run `tsc`. Run `canoa check` in your editor and in CI.
- The modules of Node need the package `@types/node` and `"types": ["node"]` in your
  `tsconfig.json`. The globals of a browser need `"dom"` in `lib`. Canoa uses the `tsconfig.json`
  next to `canoa.json`.
- When the **import** itself is wrong, such as a package that is not installed, a name that the
  package does not export, or Node types that are missing, the same `CN4601` points at the import:
  "Cannot find module 'no-such'".

## Values of type any

Some functions return `any`: `JSON.parse` is the best known. `any` tells `tsc` to check nothing, so
Canoa does not accept it where a type is written. For `const post: Post = parse(text)`,
`canoa check` with `typescript` says:

```txt
error[CN4601]: TS2345: Argument of type 'any' is not assignable to parameter of type 'never'.
```

Name a type of the library with `as`:

<!-- test: write src/main.cn -->
```canoa
import { Draft, parse } from "ts:tiny-slug"

type Post = { title: string, tags: string[], views?: int }

fn readPost(text: string): Post {
  return parse(text) as Draft
}

export fn main() {
  print(readPost("{\"title\":\"x\",\"tags\":[\"a\"]}"))
}
```

<!-- test: shell -->
```sh
canoa run
```

<!-- test: stdout -->
```text
{ title: "x", tags: ["a"], views: null }
```

`as` is the assertion of TypeScript. It checks nothing at run time: with `"title": 1` in the text,
`title` would be a `string` that holds a number. So:

- for JSON use [`std:json`](16-json.md), which checks each field and gives an error with a path;
- use `as` for values that you trust, such as an element of your own page.

`as` takes a name from a `ts:` import, not a Canoa type, and only a foreign value can stand before
it:

<!-- test: error CN4303 CN4305 -->
```canoa
#if (ts) {
  import { parse } from "ts:node:querystring"

  export fn pageOf(query: string): string {
    const page = parse(query).page as string
    const first = 1 as float
    const text: string = page
    return `${text} of ${first}`
  }
}
```

## Classes and objects

`new` works for classes of a library. Canoa has no classes of its own, so `new` before a Canoa name
is an error. The object is shared and not copied, as in TypeScript:

<!-- test: write src/main.cn -->
```canoa
import { Slugger } from "ts:tiny-slug"

fn slugsOf(titles: string[]): string[] {
  const slugger = new Slugger({ separator: "_" })
  let slugs: string[] = []
  for (const title of titles) {
    slugs.push(slugger.next(title))
  }
  return slugs
}

export fn main() {
  const a = new Slugger()
  const b = a
  const first: string = a.next("One")
  const second: string = b.next("One")
  print(`${first} ${second}`)
  print(slugsOf(["My post", "My Post", "Other"]))
}
```

<!-- test: shell -->
```sh
canoa run
```

<!-- test: stdout -->
```text
one one-1
["my_post", "my_post-1", "other"]
```

`slugs.push(slugger.next(title))` needs no extra name: the parameter of `push` is a `string` here.

A private top-level `const` can hold a foreign value: `const slugger = new Slugger()`. The compiler
warns with [CN3104](../errors/CN3104.md) that the object is made at the first use and not at the
import. A local variable or a function that makes the object is clearer.

## Callbacks

A lambda can be an argument of a library function. A parameter without a type is a foreign value. A
parameter with a type is converted and checked at each call:

<!-- test: write src/main.cn -->
```canoa
import { Slugger, slug } from "ts:tiny-slug"

fn report(text: string, times: int) {
  print(`${text}: clash ${times}`)
}

export fn main() {
  let clashes: string[] = []
  const slugger = new Slugger()
  slugger.on("clash", (text: string, times: int) => {
    clashes.push(`${text}/${times}`)
  })
  slugger.on("clash", (text) => {
    const upper: string = text.toUpperCase()
    print(upper)
  })
  slugger.on("clash", report)
  for (const title of ["One", "one", "ONE"]) {
    slugger.next(title)
  }
  print(clashes)

  const toSlug: (text: string) => string = slug
  print(["A b", "C d"].map(toSlug))
}
```

<!-- test: shell -->
```sh
canoa run
```

<!-- test: stdout -->
```text
ONE
one: clash 1
ONE
one: clash 2
["one/1", "one/2"]
["a-b", "c-d"]
```

- `text.toUpperCase()` in the second listener is the method of JavaScript, since `text` has no Canoa
  type. With a type it would be the method of Canoa.
- A named function such as `report` can be passed too. Its arguments are converted like the ones of
  a lambda.
- The last lines go the other way: `slug` becomes a Canoa function value. Write its type, and `map`
  can use it. `map` passes one argument, so the second parameter of `slug` stays empty. In
  JavaScript, `["A b"].map(slug)` would pass the index as the options.

## Promises and errors

`await` on a foreign value waits for a promise. Give the result a type, or read the fields that you
need:

<!-- test: write src/main.cn -->
```canoa
import { load } from "ts:tiny-slug"

async fn wordsOf(name: string): int {
  const info = await load(name)
  return info.words
}

extern async fn tryWords(name: string): Result<int, Error> {
  ts`load(name).then((info) => info.words)`
}

export async fn main() {
  const both = await Task.all([spawn wordsOf("a b"), spawn wordsOf("a b c")])
  print(both)

  match (await tryWords("")) {
    .Ok(words) => print(words),
    .Err(error) => print(`no words: ${error.message}`),
  }

  print(await wordsOf(""))
}
```

<!-- test: shell -->
```sh
canoa run 2>&1 || echo "exit $?"
```

<!-- test: stdout -->
```text
0 errors, 0 warnings
[2, 3]
no words: a name is needed
canoa: trap: foreign exception
exit 70
```

- `spawn` starts a Canoa function, not a foreign call. Write a small `async fn` around the call.
- **An exception of a library is not a Canoa error.** In `wordsOf`, the rejected promise stops the
  program with the trap `foreign exception`. Canoa code has no `catch`.
- To handle it, put the call into an `extern fn` with the result `Result<T, Error>`, as `tryWords`
  does. The compiler writes the `try` and `catch`. The names of `ts:` imports can be used in its
  text.

So decide for each library call: can it fail in normal use? A missing file, a bad address and a lost
connection can, and need the `extern fn`. A formatter with valid arguments cannot.

## Global names

`ts:global` gives the names that need no import in TypeScript. In Node:

<!-- test: write src/main.cn -->
```canoa
import { Date, URL } from "ts:global"

fn hostOf(address: string): string {
  return new URL(address).host
}

export fn main() {
  const day: string = new Date(0).toISOString()
  print(day)
  print(hostOf("https://example.com:8080/a?b=1"))
}
```

<!-- test: shell -->
```sh
canoa run
```

<!-- test: stdout -->
```text
1970-01-01T00:00:00.000Z
example.com:8080
```

In a browser project (`"platform": "browser"`) the page is reached in the same way. This module is
complete, and it needs a page to run:

```canoa
#if (ts) {
  import { HTMLInputElement, document } from "ts:global"

  export fn start() {
    const input = document.querySelector("#note") as HTMLInputElement
    const list = document.querySelector("#notes")!
    document
      .querySelector("#add")
      ?.addEventListener("click", () => {
        const text: string = input.value
        if (text != "") {
          const item = document.createElement("li")
          item.textContent = text
          list.append(item)
          input.value = ""
        }
      })
  }
}
```

- `querySelector` can return `null`. `!` stops the program with the trap `null value` when the
  element is missing, and `?.` skips the call.
- `as HTMLInputElement` tells `tsc` which element it is, so that `input.value` exists.
- A global name cannot be renamed with `as` in the import ([CN4203](../errors/CN4203.md)). For a name
  that Canoa does not allow, import `globalThis` and read the member.

Before you use a global, look at the [standard library](17-standard-library.md): time, JSON and
HTTP are there for all targets.

## Library types in a signature

A foreign value lives inside functions. It cannot be a parameter or a result of a Canoa function,
because its type is not a Canoa type:

<!-- test: error CN4205 -->
```canoa
import { Socket } from "ts:node:net"

export fn close(socket: Socket) {
  print("closing")
}
```

Give the type a Canoa name with [`extern type`](24-calling-native-code.md#native-objects). A value of
such a type can stand in signatures, records and arrays. Canoa code cannot call its methods, so you
write an `extern fn` for each one that you need:

<!-- test: write src/main.cn -->
```canoa
import { Slugger } from "ts:tiny-slug"

extern type Handle { ts`Slugger` }

extern fn nextOf(handle: Handle, text: string): string { ts`handle.next(text)` }

type Site = { name: string, slugs: Handle }

impl Site {
  fn create(name: string): Site {
    return { name, slugs: new Slugger() }
  }

  fn address(self, title: string): string {
    return `${self.name}/${nextOf(self.slugs, title)}`
  }
}

export fn main() {
  const site = Site.create("example.com")
  print(site.address("My Post"))
  print(site.address("My Post"))
}
```

<!-- test: shell -->
```sh
canoa run
```

<!-- test: stdout -->
```text
example.com/my-post
example.com/my-post-1
```

`slugs: new Slugger()` is the place where the foreign value gets the type `Handle`.

## A helper file in TypeScript

Some things are easier to say in TypeScript: a class that must extend a class of the library, an
object with free keys, a `switch` over a complicated union. Write them in a `.ts` file next to the
Canoa file and import it with a relative name:

<!-- test: write src/headers.ts -->
```ts
export function toList(headers: Record<string, string>): { name: string; value: string }[] {
  return Object.entries(headers).map(([name, value]) => ({ name, value }));
}

export const defaults: Record<string, string> = { accept: "text/html", host: "example.com" };
```

<!-- test: write src/main.cn -->
```canoa
import { defaults, toList } from "ts:./headers.ts"

type Header = { name: string, value: string }

export fn main() {
  const all: Header[] = toList(defaults)
  for (const header of all) {
    print(`${header.name}: ${header.value}`)
  }
}
```

A relative import belongs to your host project, so `canoa run` does not start this program. Build it
and start it from a file of your own:

<!-- test: write start.ts -->
```ts
import { cn_main } from "./src/main.cn.ts";

cn_main();
```

<!-- test: shell -->
```sh
canoa run 2>&1 || echo "exit $?"
canoa build 2>/dev/null
node start.ts
```

<!-- test: stdout -->
```text
canoa: `main` needs the host project on `ts`: foreign import `ts:./headers.ts` needs files or native dependencies of the host. Run it from `npm`: `npm run dev`.
exit 2
accept: text/html
host: example.com
```

In a project with Vite the development server does this for you; see
[Canoa inside a native app](26-canoa-in-native-apps.md).

## One module for all targets

A `ts:` import ties a module to TypeScript. Keep the tie in one small module with a Canoa signature,
and give the other targets their own version. The rest of the program does not see the difference.

<!-- test: write canoa.json -->
```json
{
  "name": "posts",
  "src": "src",
  "main": "main.cn",
  "targets": {
    "ts": { "platform": "node" },
    "rust": {}
  }
}
```

<!-- test: write src/slugs.cn -->
```canoa
#if (ts) {
  import { slug } from "ts:tiny-slug"

  export fn slugOf(title: string): string {
    return slug(title)
  }
} #else {
  export fn slugOf(title: string): string {
    let words = [""]
    for (const c of title.toLowerCase()) {
      if ((c >= 'a' && c <= 'z') || (c >= '0' && c <= '9')) {
        words[words.length - 1] += string(c)
      } else {
        words.push("")
      }
    }
    return words.filter((word) => word != "").join("-")
  }
}

test "a slug has small letters, digits and single dashes" {
  assertEqual(slugOf("  Hello, big World! "), "hello-big-world")
  assertEqual(slugOf("Çedilha 2"), "edilha-2")
  assertEqual(slugOf("?"), "")
}
```

<!-- test: write src/main.cn -->
```canoa
import { slugOf } from "./slugs"

export fn main() {
  print(slugOf("Hello, big World!"))
}
```

<!-- test: shell -->
```sh
canoa test
canoa run --target ts
canoa run --target rust
```

<!-- test: stdout -->
```text
ok a slug has small letters, digits and single dashes
hello-big-world
hello-big-world
```

The tests are the important part. They run on both targets, so they show whether your version does
the same as the package, also for `"Çedilha"`.

Look at the second version again: it is short, and it works on every target. For a package this
small, the honest answer is to drop the package. A `ts:` import pays off for a large library, a
library that your team knows, or something that only exists there, such as the page of a browser. On
the other targets, a crate, a Swift package or a Kotlin library is reached with
[`extern fn`](24-calling-native-code.md).

## Update a package

Canoa keeps no list of packages. Versions are in your `package.json` and in the lock file of your
package manager, as in every TypeScript project. Canoa also does not record the types of a package.
After an update:

1. run `canoa check` with `typescript` in the project: a function that changed its types, or is gone,
   is an error at the line that uses it;
2. run `canoa test`: a function with the same types and a new result is seen only by a test;
3. read the list of changes of the package for what neither can see, such as a new exception.

Few places to look at is one more reason to use a library in one module.

`npm` is not needed for a program that has no package: `canoa run` needs only Node.

## What it costs

- **A call is a normal call.** `slug(title)` in Canoa is `slug(title)` in the output.
- **A conversion of an array or a record is a copy.** Ask the library for what you need, convert it
  once, and not in each turn of a loop.
- **A value that you pass is copied when you use it again.** `canoa check --copies` lists these
  copies with the reason `used-later`. It does not list the copy of a conversion in 0.1.
- **The page gets larger.** The size of the package counts, as in every TypeScript project.

## Not in 0.1

- types from `.d.ts` files in Canoa code: you write the type that you need;
- foreign values on Rust, Swift and Kotlin: use `extern fn` there;
- a `catch` for library exceptions, other than `extern fn` with `Result`;
- `extends`, `instanceof`, `typeof` and tagged templates: use a helper file;
- `for (const x of foreign)` and `for await`: convert to an array first;
- `spawn` of a foreign call.

## Reference

| Form | Meaning |
| --- | --- |
| `import { a } from "ts:package"` | names of a package or a Node module |
| `import x from "ts:package"`, `import * as x from "ts:package"` | the default export, all exports |
| `import { a } from "ts:./file.ts"` | a TypeScript file of the project; needs the host project |
| `import { a } from "ts:global"` | a global name |
| `const x: T = foreign` | convert: copy, check whole numbers |
| `foreign as Name` | name a TypeScript type; no check at run time |
| `foreign!` | trap `null value` when it is absent |
| `new Name(...)` | make an object of a library class |
| ``extern type T { ts`Name` }`` | a library type for Canoa signatures |
| ``extern fn f(): Result<T, Error> { ts`...` }`` | catch an exception of a library |

| Code | Reason |
| --- | --- |
| [CN4301](../errors/CN4301.md) | an operation needs a Canoa type |
| [CN4303](../errors/CN4303.md), [CN4305](../errors/CN4305.md) | `as` on a Canoa value, `as` with a Canoa type |
| [CN4304](../errors/CN4304.md) | `new` before a Canoa name |
| [CN4205](../errors/CN4205.md) | a library type in a signature |
| [CN4402](../errors/CN4402.md) | a `ts:` name in code for another target |
| [CN4601](../errors/CN4601.md) | an error of `tsc` |
| [CN5202](../errors/CN5202.md) | `tsc` did not run |

## Exercises

1. Which lines are refused, and why?

   ```txt
   const slugger = new Slugger()
   const a = slugger.next("x")
   print(a)
   const b: string = a
   print(b)
   if (a == "x") { print("same") }
   ```

2. Write `fn fileName(path: string): string` that uses `basename` of `node:path` on TypeScript and
   plain Canoa code on the other targets.
3. `readFileSync` of `node:fs` throws when a file does not exist. Write
   `readText(path: string): Result<string, Error>` for the target `ts`, and a program that prints
   `missing` for a file that does not exist.
4. A library has `search(text: string): { id: number; score: number }[]`. Write the record type
   for the result, and say which field is an `int`.

<details>
<summary>Answers</summary>

1. `print(a)` and `a == "x"` are refused with CN4301: `a` is a foreign value. `const b: string = a`
   converts it, so `print(b)` is fine, and `b == "x"` would be too.

2. Both branches have the same signature:

<!-- test: run -->
```canoa
#if (ts) {
  import { basename } from "ts:node:path"

  fn fileName(path: string): string {
    return basename(path)
  }
} #else {
  fn fileName(path: string): string {
    return path.split("/").at(-1) ?? path
  }
}

export fn main() {
  print(fileName("/notes/today.txt"))
}
```

```text
today.txt
```

   They still differ for `"/notes/"`: Node ignores the last `/`. A test on both targets finds that.

3. The exception becomes `.Err`:

<!-- test: write canoa.json -->
```json
{
  "name": "posts",
  "src": "src",
  "main": "main.cn",
  "targets": {
    "ts": { "platform": "node" }
  }
}
```

<!-- test: write src/main.cn -->
```canoa
import { readFileSync } from "ts:node:fs"

extern fn readText(path: string): Result<string, Error> { ts`readFileSync(path, "utf8")` }

export fn main() {
  match (readText("no-such-file.txt")) {
    .Ok(text) => print(text),
    .Err(_) => print("missing"),
  }
}
```

<!-- test: shell -->
```sh
canoa run
```

<!-- test: stdout -->
```text
missing
```

4. `type Hit = { id: int, score: float }`. An id is a whole number. A score such as `0.75` as an
   `int` would stop the program with `conversion out of range`.

</details>

---

[Previous: Calling native code](24-calling-native-code.md) · [Contents](README.md) · [Next: Canoa inside a native app](26-canoa-in-native-apps.md)
