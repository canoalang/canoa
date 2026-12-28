# 1. Getting started

In this chapter you install Canoa, write a program, run it on more than one target, test it, and
build it into code that another project can use. It takes about fifteen minutes. You need to know
a language with types, such as TypeScript, Rust, Swift or Kotlin, and how to use a terminal.

## Contents

- [What Canoa is](#what-canoa-is)
- [Install](#install)
- [The first program](#the-first-program)
- [Run it on another target](#run-it-on-another-target)
- [Read an error](#read-an-error)
- [A second module](#a-second-module)
- [Test it](#test-it)
- [Check and format](#check-and-format)
- [Build](#build)
- [Start from a template](#start-from-a-template)
- [Add Canoa to a project that you have](#add-canoa-to-a-project-that-you-have)
- [Set up the editor](#set-up-the-editor)
- [Reference](#reference)
- [Exercises](#exercises)

## What Canoa is

Canoa is a new language with types. Its syntax is close to TypeScript. The compiler does not make a
program of its own: it writes source code in TypeScript, Rust, Swift or Kotlin, and the tools of that language
do the rest. So one module can be a function of a web page, a crate of a server, and a part of an
iPhone or an Android app.

The same source gives the same result on each target. An `int` that is too large stops the program
on all four of them, a list prints the same text, and a sort gives the same order. This is why the
examples of this course show one output and not four.

Two ideas may be new to you, and the next chapters come back to them:

- **A value is yours.** Assigning a list or a record gives a copy, and nobody else changes it.
- **A failure is a value.** A function that can fail returns a `Result`. There are no exceptions.

## Install

Canoa 0.1 has no published release yet, and the npm package `canoa` is not on the registry. You
build the compiler from a checkout of its repository. You need Rust 1.98 or later. Run this in the
folder of the repository:

```sh
cargo install --path crates/canoa_cli --locked
canoa --version
```

The build takes a few minutes the first time. Cargo puts the one program `canoa` into its folder
for programs, `~/.cargo/bin`, which the Rust installer adds to your PATH. To get a newer version,
update the checkout and run the same command again. To remove it, run
`cargo uninstall canoa_cli`.

The last command prints the version:

<!-- test: shell -->
```sh
canoa --version
```

<!-- test: stdout -->
```text
canoa 0.1.0
```

`canoa` is all that you need to check, format and build Canoa code. To *run* a program or its
tests, you also need the tools of the target:

| Target | Tools |
| --- | --- |
| `ts` | Node.js 24 or later |
| `rust` | Cargo and Rust 1.98 or later |
| `swift` | Swift 6.2 or later |
| `kotlin` | a full JDK, and Gradle |

Start with `ts`: Node.js is enough for most of this course.

## The first program

A project is a folder with a file `canoa.json` and a source folder. Make both by hand this one
time, so that nothing in them is a mystery:

<!-- test: shell -->
```sh
mkdir -p hello/src
cd hello
```

`canoa.json` names the project, the entry module, and the targets:

<!-- test: write canoa.json -->
```json
{
  "name": "hello",
  "src": "src",
  "main": "main.cn",
  "targets": {
    "ts": { "platform": "node" },
    "rust": {}
  }
}
```

The program goes into `src/main.cn`. Files of Canoa end in `.cn` or in `.canoa`. Both mean the
same; this course uses the short one.

<!-- test: write src/main.cn -->
```canoa
export fn main(args: string[]) {
  const name = args.at(0) ?? "world"
  print(`Hello, ${name}!`)
}
```

Run it:

<!-- test: shell -->
```sh
canoa run
canoa run -- Ann
```

<!-- test: stdout -->
```text
Hello, world!
Hello, Ann!
```

What you see in the program:

- `fn` starts a function. `export fn main` is the entry of the program, in the module that `main`
  in `canoa.json` names. Its parameter is optional: `export fn main()` works too.
- `args.at(0)` gives the first argument, or `null` when there is none. `??` gives a default for
  `null`, as in TypeScript.
- `print` writes one value and a line end. It takes any value, also a list or a record.
- There are no semicolons, and strings stand in double quotes or in backticks.

After `--`, the arguments go to your program and not to `canoa`.

## Run it on another target

`canoa run` takes the first target of `canoa.json`, which is `ts` here. Ask for another one with
`--target`:

<!-- test: shell -->
```sh
canoa run --target rust -- Ann
```

<!-- test: stdout -->
```text
Hello, Ann!
```

The first run on a target takes longer, because the compiler of that target starts from nothing.
`canoa` keeps the generated code and the build of each target in the folder `.canoa/` of the
project, and the next run uses them again. You can delete that folder at any time. Do not commit
it, except for `.canoa/api/`, which [chapter 26](26-canoa-in-native-apps.md) explains.

For Swift and Kotlin, add the target to `canoa.json` with the one key that each of them needs:

```json
"swift": { "module": "Hello" },
"kotlin": { "package": "dev.example.hello", "platform": "jvm" }
```

## Read an error

Canoa checks the types before it writes any code. This program has a mistake that JavaScript only
shows at run time:

<!-- test: error CN2121 -->
```canoa
export fn area(width: int, height: int): int {
  return width * height
}

export fn main() {
  print(area(3, "4"))
}
```

`canoa run`, `canoa check` and the editor all show the same message:

```txt
error[CN2121]: Expected `int`, found `string`.
 --> src/main.cn:6:17
  |
6 |   print(area(3, "4"))
  |                 ^^^
```

The first line has the code and the reason. The second has the file, the line and the column. Many
messages also have a `help:` line with the right form, and when that form is certain,
`canoa fix` writes it into the file for you. A part of the TypeScript that you paste into a Canoa
file is corrected in this way: `'text'` becomes `"text"`, and `===` becomes `==`.

Each code has a page with an example in [`website/errors/`](../errors/CN2121.md), and
[chapter 34](34-common-errors.md) explains the frequent ones.

## A second module

Each file is a module. Put the greeting into its own file, `src/greet.cn`:

<!-- test: write src/greet.cn -->
```canoa
export type Person = { name: string, language: string }

export fn greeting(person: Person): string {
  const hello = match (person.language) {
    "pt" => "Olá",
    "fr" => "Bonjour",
    _ => "Hello",
  }
  return `${hello}, ${person.name}!`
}
```

`export` makes a name visible to the other modules of the project. `type` gives a name to a record,
and `match` chooses a value: its last arm, `_`, takes what the others leave.

Now `src/main.cn` imports it. The path has no extension:

<!-- test: write src/main.cn -->
```canoa
import { Person, greeting } from "./greet"

export fn main() {
  const people: Person[] = [
    { name: "Ana", language: "pt" },
    { name: "Luc", language: "fr" },
    { name: "Zoe", language: "en" },
  ]
  for (const person of people) {
    print(greeting(person))
  }
}
```

<!-- test: shell -->
```sh
canoa run
```

<!-- test: stdout -->
```text
Olá, Ana!
Bonjour, Luc!
Hello, Zoe!
```

## Test it

A test stands in the module that it tests. There is no test library to install. Add a test block to
the end of `src/greet.cn`, so that the file is:

<!-- test: write src/greet.cn -->
```canoa
export type Person = { name: string, language: string }

export fn greeting(person: Person): string {
  const hello = match (person.language) {
    "pt" => "Olá",
    "fr" => "Bonjour",
    _ => "Hello",
  }
  return `${hello}, ${person.name}!`
}

test "a greeting uses the language of the person" {
  assertEqual(greeting({ name: "Ana", language: "pt" }), "Olá, Ana!")
  assertEqual(greeting({ name: "Kim", language: "ko" }), "Hello, Kim!")
}
```

<!-- test: shell -->
```sh
canoa test --target ts
```

<!-- test: stdout -->
```text
ok a greeting uses the language of the person
```

`canoa test` without `--target` runs the tests on every target of `canoa.json` and compares the
results. A build leaves the test blocks out. [Chapter 15](15-testing.md) has the rest.

## Check and format

You use these three commands all day:

```sh
canoa check     # find the errors, write no code
canoa fmt       # format the sources: two spaces, at most 100 columns
canoa fix       # apply the corrections that are safe
```

`canoa check` is fast enough to run at each save; `canoa watch` does that for you, and builds too.
Its exit status is 0 when the program has no error, so a CI job can use it:

<!-- test: shell -->
```sh
canoa sync
canoa check
canoa fmt --check
```

`canoa sync` records the native API of the project in `.canoa/api/`. Without that record,
`canoa check` gives the warning [CN4502](../errors/CN4502.md), which is no error. You can also see
the warning [CN5202](../errors/CN5202.md): it says that the project has no `typescript` package, so
nobody checked the generated TypeScript. Both go away in a real project, and neither stops you now.

## Build

`canoa run` hides the generated code. `canoa build` puts it where you want it:

<!-- test: shell -->
```sh
canoa build --target ts --out-dir generated
find generated -name '*.ts' | sort
```

<!-- test: stdout -->
```text
generated/cn_rt.ts
generated/src/greet.cn.ts
generated/src/main.cn.ts
```

Each module becomes one file, and `cn_rt.ts` is the small runtime that they share. The generated
functions keep the names and the types of your source:

<!-- test: shell -->
```sh
grep 'export function greeting' generated/src/greet.cn.ts
```

<!-- test: stdout -->
```text
export function greeting(person: Person): string {
```

TypeScript code imports the function as from any other module. Without a target,
`canoa build` writes the code of every target of `canoa.json`. How a Cargo, SwiftPM, Gradle or Vite
project takes that code is the subject of [chapter 26](26-canoa-in-native-apps.md).

## Start from a template

For a real project, let `canoa new` write the files. It uses no network and starts no other tool:

<!-- test: shell -->
```sh
cd ..
canoa new shapes --template library > /dev/null
cd shapes
canoa test --target ts
```

<!-- test: stdout -->
```text
ok greet says hello
```

| Template | You get |
| --- | --- |
| `library` | a package for the four targets |
| `api` | an HTTP server in Rust |
| `web` | a page with Vite |
| `swift` | a SwiftPM package; `--ios` adds a SwiftUI app |
| `kotlin` | a Gradle project; `--android` adds an Android app |
| `workspace` | several apps around one shared package |

The command ends with the next steps, `canoa install` and `npm run dev`. The npm package `canoa` is
not published, so `canoa install` leaves it out, and in 0.1 the scripts call the `canoa` of your
computer. The `web` template needs that
package for its Vite plugin: [chapter 32](32-project-web.md) builds a page without it.

## Add Canoa to a project that you have

In the folder of a Node.js, Cargo, SwiftPM or Gradle project, `canoa init` adds `canoa.json`, a
first module, and what the build of that project needs. It never changes a file that exists. It
prints the lines that you add yourself.

<!-- test: shell -->
```sh
cd ..
mkdir -p app
cd app
printf '%s\n' '{ "private": true, "type": "module" }' > package.json
canoa init > /dev/null
canoa run
```

<!-- test: stdout -->
```text
Hello, world!
```

## Set up the editor

The repository has extensions for VS Code and for Zed. Neither is in a store yet, so you build them
from the checkout; [the editor guide](../../editors/README.md) has the steps. Both start
`canoa lsp`, the language server of the same program, so the editor shows exactly the errors of
`canoa check`. You get
completion, types on hover, go to definition, quick fixes and formatting.

Another editor with support for language servers works too: tell it to start `canoa lsp` for files
that end in `.cn` and `.canoa`.

## Reference

| Command | What it does |
| --- | --- |
| `canoa new <dir> --template <name>` | writes a new project |
| `canoa init` | adds Canoa to the project of this folder |
| `canoa run [--target t] [-- args]` | builds the program and runs it |
| `canoa test [--target t]` | runs the `test` blocks |
| `canoa check` | finds errors, writes no code |
| `canoa fmt`, `canoa fmt --check` | formats the sources, or says which are not formatted |
| `canoa fix` | applies the safe corrections |
| `canoa build [--target t [--out-dir d]]` | writes the code of the targets |
| `canoa watch` | builds again at each change, until Ctrl-C |
| `canoa sync` | records the native API |
| `canoa <command> --help` | shows the options of a command |

[Chapter 28](28-toolchain.md) describes each command and every key of `canoa.json`.

The words of this chapter:

| Word | Meaning |
| --- | --- |
| target | a language that Canoa writes: `ts`, `rust`, `swift` or `kotlin` |
| module | one source file |
| package | a folder with a `canoa.json` |
| entry | the module that `main` names, with its `export fn main` |
| trap | the program stops with a message, because going on would be wrong ([chapter 13](13-errors.md)) |

## Exercises

1. Write a program that takes any number of names and greets each one. With no argument it greets
   the world.

<details>
<summary>Answer</summary>

`args` is a `string[]`, so a loop can go over it. An empty list needs its own case.

<!-- test: run -->
```canoa
export fn main(args: string[]) {
  const names = args.length == 0 ? ["world"] : args
  for (const name of names) {
    print(`Hello, ${name}!`)
  }
}
```

```text
Hello, world!
```

</details>

2. This program is TypeScript. Paste it into `src/main.cn`, run `canoa fix`, and then correct what
   is left.

   ```ts
   function double(x: number): number {
     return x * 2;
   }
   console.log(double(21));
   ```

<details>
<summary>Answer</summary>

`function` is `fn`, `number` is `int` or `float`, `console.log` is `print`, and a statement cannot
stand outside a function: the work of a program starts in `main`.

<!-- test: run -->
```canoa
fn double(x: int): int {
  return x * 2
}

export fn main() {
  print(double(21))
}
```

```text
42
```

</details>

3. Add a function `farewell` to a module, with a test, and make the test fail on purpose. What does
   `canoa test` print, and what is its exit status?

<details>
<summary>Answer</summary>

It prints a line that starts with `FAILED`, with the two values and the line of the assertion, and
the exit status is 1. So a CI job stops there. The version that passes:

<!-- test: test -->
```canoa
export fn farewell(name: string): string {
  return `Bye, ${name}!`
}

test "farewell names the person" {
  assertEqual(farewell("Ann"), "Bye, Ann!")
}
```

```text
ok farewell names the person
```

</details>

---

[Contents](README.md) · [Next: Values and variables](02-values-and-variables.md)
