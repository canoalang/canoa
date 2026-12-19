# L4: the TypeScript check and the engine

Question: can `canoa check` use the project's own `tsc`, can a conversion reject `any`, and can the editor use
`tsc --api`? Authority: [ROAD, L4](../../spec/decisions/ROAD-scope-and-order.md), FFI11, FFI5a, and
[sections 4.3 and 4.7 of the editors chapter](../../spec/toolchain/editors-and-lsp.md).

## Result

| Gate of ROAD | TypeScript 6.0.3 | TypeScript 7.0.2 | TypeScript 7.1 (development build) |
| --- | --- | --- | --- |
| A wrong `extern` is reported at the Canoa line and column | yes | yes | yes |
| The check takes under 1 second | **no**: 1009 ms | yes: 251 ms | yes: 146 ms |
| The conversion rejects `any`, for 15 of 15 types | yes | yes | yes |
| Hover inside raw `ts` text | no API | yes | yes |

**Decision.** FFI11 and FFI5a stay as they are:

- The rule "`any` where a Canoa type is written is an error" stays. The same form rejects an `unknown`.
- The engine of step M7 can be built. Its interface is section 4.3 of the chapter. A client for both wire forms with
  hover, completion, an edit and the stop is the 71 lines of `engine.py`. Section 4.7 needs the changes below.
- No fallback is used. TypeScript 6.0 has no API, as the chapter says, so it has the check only.

Two points stay open:

- TypeScript 6.0.3 misses the budget of 1 second by the time that the compiler needs to start and to read the `dom`
  library: a project with one empty file takes 346 ms with no `dom` and 1158 ms with it. Question O19 asks the owner whether the budget holds for it.
- TypeScript 7.1 has stable releases (`latest` was 7.1.2 on 2026-12-19). This host had no stable 7.1, so the column is a
  development build of 2026-11-21. Run the lab on the stable version before the row enters the table of TOOL9.

## The wire form of 7.1

These forms were run. They differ from section 4.7, which was read from the source of 7.1.1-rc:

| Step | Section 4.7 | Measured |
| --- | --- | --- |
| the project `P` | `projects[0].id`, a number | `projects[0].handle`, a number. `id` is the path, and a question with it is an error. |
| a symbol in a question | the symbol | 7.0: the `id` of the answer. 7.1: the `reference` of the answer, an object. A type is its `id` on both. |
| a file was written | `updateSnapshot` with a `fileSystem` layer | The same, and `openProjects` again. Without it the project stays dirty and answers from the old text, with no error. |

The answer of `updateSnapshot` names only the projects that changed, so the client keeps the first `P`.

## The numbers

The median of 20 checks, each after an edit, with the release build of `canoa`. The time is the whole command: Canoa, the
write of the check folder, and `tsc`. No web example exists in `examples/` yet, so the page is the one of
`ci/test_foreign.py` with the `dom` library. Measure again on the web app of M5-11.

| Project | 6.0.3 | 7.0.2 | 7.1 |
| --- | --- | --- | --- |
| 1 module, 28 lines | 1009 ms | 251 ms | 146 ms |
| 20 modules, 484 lines | 1174 ms | 265 ms | 156 ms |

| Engine | 7.0.2 | 7.1 |
| --- | --- | --- |
| start and open the project | 39 ms | 30 ms |
| first hover, in raw text | 28 ms | 31 ms |
| next hover, on a library name | 0.5 ms | 0.8 ms |
| completion after `document.` (271 names) | 2.1 ms | 1.7 ms |
| an edit | 0.7 ms | 0.7 ms |

Host: Intel Core i9-10850K, Linux 7.3, Node 26.15.1. The machine was not idle (load 8 to 10 on 20 threads), so the numbers
are an upper bound, not a baseline. The raw results are in `results/linux-x64.json`.

## Run it

```sh
cargo build --release -p canoa_cli
python3 labs/typescript-check/run.py target/release/canoa \
  tests/conformance/node_modules/tsc-oldest tests/conformance/node_modules/tsc-newest
python3 ci/test_native_errors.py target/release/canoa --target ts
```

The second command is the gate of the wrong `extern`. `run.py` stops when a conversion gives any error but CN4601, or when an
answer of the engine is wrong. The list `accepted` holds the conversions that `tsc` let through; it is empty.
