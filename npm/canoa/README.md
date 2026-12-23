# Canoa

A statically typed language for TypeScript developers. It compiles to TypeScript, Rust, Swift and Kotlin source, with
the same behaviour on every target. This package holds the command `canoa`, the Vite plugin and the Bun loader.

```sh
npm create canoa@latest my-app
```

Or add it to a project that you have:

```sh
npm install --save-dev --save-exact canoa
npx canoa init
npx canoa check
```

It needs Node 24 or later. The compiler is one executable: the package manager installs the package of your system,
`@canoa/cli-<system>-<processor>`, as an optional dependency, and nothing is downloaded later. When it is not found,
install again with optional dependencies, or set `CANOA_BINARY` to the path of a `canoa` executable.

## Vite

```ts
// vite.config.ts
import { defineConfig } from "vite";
import canoa from "canoa/vite";

export default defineConfig({
  plugins: [canoa()],
  worker: { plugins: () => [canoa()] },
});
```

## Bun

```ts
// preload.ts: bun run --preload ./preload.ts, or bun test --preload ./preload.ts
import { plugin } from "bun";
import canoa from "canoa/bun";

plugin(await canoa());
```

The course, the guides and the page of each diagnostic are in the
[repository](https://github.com/canoalang/canoa/tree/main/website).

## License

MIT or Apache License 2.0, at your option.
