# Build-service examples

These two projects demonstrate typed imports from both source extensions and a
generic function behind a monomorphic exported wrapper. Open either folder in VS Code or Zed. The compiler writes
current declarations under `.canoa/types`; it keeps executable modules in memory
for the loader.

From the repository root, build the compiler and install the pinned package tools:

```sh
cargo build -p canoa_cli
(cd npm/canoa && npm ci --ignore-scripts)
export CANOA_BINARY="$(pwd)/target/debug/canoa"
```

The examples use the repository’s private local npm package. They require the
explicit executable override; no binary is downloaded. In a packaged installation,
the launcher instead resolves its matching optional platform package.

## Vite server build

```sh
cd examples/tools/vite
npm install --ignore-scripts
../../../target/debug/canoa sync
npm run check
npm run build
npm start
```

This example builds a server entry with Vite and executes its JavaScript bundle
with Node. It prints `Hello, Ada!` and `42`, matching `expected.txt`.
For a browser application use the same plugin with the application’s usual HTML
entry; add `canoa()` to `worker.plugins` when workers import Canoa.

## Bun runtime and tests

```sh
cd examples/tools/bun
bun install --ignore-scripts
bun run start
bun test
```

The awaited preload registers the loader before either source extension is
imported. The program prints the same two lines, and the test checks the imported
record type and the wrapper’s result. Direct native calls to generic Canoa
functions require compiler-internal capability arguments; use monomorphic
wrappers for native clients. `NODE_ENV=production` selects release mode.

The integration harness verifies the checked-in examples without writing build
outputs into them: `python3 npm/test_tool_examples.py target/debug/canoa`.
