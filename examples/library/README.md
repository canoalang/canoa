# A library for four targets

[duration](duration/src/text.cn) is a package that reads and writes durations such as `1h 30m`.
That module uses only the language. [file.cn](duration/src/file.cn) holds the code that depends on
the platform: `age(path)` is the seconds since a file changed. [main.cn](src/main.cn) is a program
that names the package in the `dependencies` of [canoa.json](canoa.json).

```sh
canoa run --target ts       # or rust, swift, kotlin
cd duration && canoa test   # the tests on the four targets, which must agree
```

- `public` puts a function into the native API: Rust, Swift, Kotlin and TypeScript code can call it.
- A bad text is a `Result`, not a trap, so each host can handle it.
- After a change of a `public` signature, run `canoa sync` in `duration`: `.canoa/api/` is committed.

## Code for each platform

- Each target has its native code in a file of its own language: [changeAt.ts](duration/src/changeAt.ts),
  [change_at.rs](duration/src/change_at.rs), [ChangeAt.swift](duration/src/ChangeAt.swift) and
  [ChangeAt.kt](duration/src/ChangeAt.kt). `extern fn changedAt(...) from "./changeAt"` in `file.cn`
  calls the function of that name in the file of the target. Files and functions have the names that
  each language uses, so Rust has `changed_at` in `change_at.rs`. Another spelling of a file name, such as
  `ChangeAt.rs` or `change-at.rs`, works too.
- The native files give only the time. `age` is Canoa, so it is the same everywhere.
- `#if (!browser)` leaves the module empty in a page, which has no files. A page can still import
  `duration/text`.

[Chapter 23](../../website/learn/23-platform-code.md) and
[chapter 24](../../website/learn/24-calling-native-code.md) of the course explain both. For a library
that native projects build, see [shared](../shared/src/todo.cn) and the
[hosts](../README.md#one-application-on-four-targets).
