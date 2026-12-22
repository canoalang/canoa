# Canoa guides

Guides for Canoa 0.1. Every Canoa block in them is checked by the compiler, and the
commands and programs with an output are run by `ci/test_guides.py`:

```sh
cargo build --release -p canoa_cli
python3 ci/test_guides.py target/release/canoa
python3 ci/test_guides.py target/release/canoa --target ts --target rust --target swift
```

The programs run on TypeScript by default. Each `--target` runs them on that target
instead, with its tools on PATH ([quick start](quick-start.md#install)).

| Guide | Content |
| --- | --- |
| [Quick start](quick-start.md) | build the compiler, create a project, test, run, check and build it |
| [The language](language.md) | values, records, enums, generics, functions, loops, strings, collections, errors, modules and tests |
| [TypeScript differences](typescript-differences.md) | the forms that read like TypeScript and mean something else, and the TypeScript forms that Canoa does not have |
| [Performance costs](performance.md) | the costs that stay in 0.1, each with its way out |
| [The native boundary](native-boundary.md) | what `public` declarations and `extern fn` can pass between Canoa and native code |

For a complete course with many more examples, read [Learn Canoa](../learn/README.md).

The [error pages](../errors/) explain each diagnostic code. The specification in
[`spec/`](../../spec/README.md) holds the rules.
