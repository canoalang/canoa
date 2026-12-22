# website

The Canoa documentation:

- [`learn/`](learn/README.md): the course, from the first program to native libraries and
  complete projects, checked by `ci/test_guides.py`;
- [`guide/`](guide/README.md): the user guides, checked by `ci/test_guides.py`;
- [`coming-from-typescript.md`](coming-from-typescript.md): each TypeScript form with its
  Canoa form, printed from the table of the compiler (`crates/canoa_base/src/ts_forms.rs`);
- [`errors/`](errors/): one page for each diagnostic code; the language server links
  each diagnostic to `https://canoalang.org/errors/<code>`.

The language reference is the specification in [`spec/`](../spec/README.md). A
playground, with the compiler built to wasm, is a later stage (ROAD).
