# Learn Canoa

A complete course in Canoa 0.1, from the first program to native libraries, compilers and
services. Read it in order, or open the chapter that you need: each one stands alone and
links to what it uses.

Every program here is checked by the compiler and run by `ci/test_guides.py`, on
TypeScript, Rust, Swift and Kotlin. The output under a program is the output of that run.

## Part I: The language

| Chapter | You learn to |
| --- | --- |
| [1. Getting started](01-getting-started.md) | install Canoa, make a project, run it, test it, build it |
| [2. Values and variables](02-values-and-variables.md) | use `const`, `let`, copies and `&` |
| [3. Numbers](03-numbers.md) | calculate with `int`, `float` and fixed-width numbers |
| [4. Text](04-text.md) | build, search, split and format strings |
| [5. Control flow](05-control-flow.md) | branch and loop |
| [6. Functions and lambdas](06-functions-and-lambdas.md) | write functions, defaults, lambdas and closures |
| [7. Records and tuples](07-records-and-tuples.md) | model data with named fields |
| [8. Enums and match](08-enums-and-match.md) | model choices, and handle each one |
| [9. Optionals](09-optionals.md) | work with a value that may be absent |
| [10. Arrays](10-arrays.md) | store, transform, sort and search lists |
| [11. Maps and sets](11-maps-and-sets.md) | look values up, count, group and remove duplicates |

## Part II: Programs

| Chapter | You learn to |
| --- | --- |
| [12. Methods](12-methods.md) | give a type its own functions with `impl` |
| [13. Errors](13-errors.md) | return errors with `Result` and `try`, and know when to trap |
| [14. Modules and packages](14-modules.md) | split a program into files |
| [15. Testing](15-testing.md) | write tests that sit next to the code |
| [16. JSON](16-json.md) | read and write typed JSON |
| [17. The standard library](17-standard-library.md) | use time, the environment, arguments and safe HTML |
| [18. Async and tasks](18-async.md) | wait, run work at the same time, collect results |

## Part III: Advanced

| Chapter | You learn to |
| --- | --- |
| [19. Generics and capabilities](19-generics.md) | write code for many types |
| [20. Ownership and performance](20-ownership-and-performance.md) | see each copy, and remove it |
| [21. State and closures](21-state-and-closures.md) | share state on purpose |
| [22. Bits and bytes](22-bits-and-bytes.md) | read and write binary formats |
| [23. Platform code](23-platform-code.md) | choose code by target |
| [24. Calling native code](24-calling-native-code.md) | call Rust, Swift, Kotlin and TypeScript functions |
| [25. TypeScript libraries](25-typescript-libraries.md) | import an npm package with its types |
| [26. Canoa inside a native app](26-canoa-in-native-apps.md) | call Canoa from Cargo, SwiftPM, Gradle and npm projects |
| [27. HTTP](27-http.md) | fetch from TypeScript, serve from Rust |
| [28. The toolchain](28-toolchain.md) | use each command, the config file, CI and editors |

## Part IV: Practice

| Chapter | You find |
| --- | --- |
| [29. Cookbook](29-cookbook.md) | short answers to common tasks |
| [30. Project: a calculator language](30-project-calculator.md) | a lexer, a parser and an evaluator |
| [31. Project: an inventory](31-project-inventory.md) | a program of several modules with tests |
| [32. Project: a web page and its service](32-project-web.md) | one model shared by a server and a page |
| [33. Cheat sheet](33-cheat-sheet.md) | the whole language on one page |
| [34. Common errors](34-common-errors.md) | what each frequent message means, and the fix |

## If you come from TypeScript

Read [chapter 2](02-values-and-variables.md) first, because values work in another way.
Then keep [TypeScript differences](../guide/typescript-differences.md) open: it lists the
forms that look the same and mean something else.

## How to read the examples

A program with `main` prints the text of the block below it:

<!-- test: run -->
```canoa
export fn main() {
  print("Hello, Canoa")
}
```

```text
Hello, Canoa
```

An example without output is a complete module that the compiler accepts. An example that
shows a mistake says so in the text before it.

To try one, make a project ([chapter 1](01-getting-started.md)), paste the example in
`src/main.cn` and run `canoa run`.
