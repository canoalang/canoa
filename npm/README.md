# Local npm distribution

The launcher and `canoa/binary` resolver prefer `CANOA_BINARY`, then resolve the
matching `@canoa/cli-<system>-<architecture>` package from the main package.
The launcher preserves arguments, standard streams, signals and exit status.
It never searches PATH, downloads an executable, or runs an install script.

Prepare private local packages from binaries you have built and verified:

```sh
cargo build --release -p canoa_cli
python3 npm/prepare.py dist/npm-local --version 0.1.0 \
  --binary linux-x64=target/release/canoa
cd dist/npm-local/cli-linux-x64 && npm pack --ignore-scripts
cd ../canoa && npm pack --ignore-scripts
```

The destination must not exist. Supply another `--binary`, for example
`darwin-arm64=/path/to/canoa`, for each additional native artifact. The exact
optional dependency list contains only supplied platforms. Every staged package
is private. With `--public` it is not, and then all six platforms are required:
`docs/release.md` has the steps of a release.
Preparation copies the supplied executable; it does not cross-compile or verify
its ABI. A normal Linux host build does not establish the static musl release gate.

Install both tarballs together in a fresh consumer with `npm install --offline
--ignore-scripts /absolute/path/to/platform.tgz /absolute/path/to/canoa.tgz`.
Then invoke `node_modules/.bin/canoa --version`. JavaScript and declaration assets are copied from the verified package build;
sources are excluded from tarballs.

Run the offline regression with Node 24+ and npm on PATH:

```sh
CANOA_TEST_BINARY=target/debug/canoa python3 -B npm/test_packages.py
```

Checks cover tarball contents, executable permissions, exact pins, fresh install,
spaces, literal shell characters, missing packages/executables, exit forwarding
and the real compiler version. The fake executable test requires a POSIX host.

`canoa/vite` and `canoa/bun` use the shared `canoa service --stdio` process.
Vite supports development reloads, production builds and per-environment runtime
selection. Bun supports an awaited preload factory for `bun run` and `bun test`.
Both load `.cn` and `.canoa` modules from memory and report compiler diagnostics.

```ts
// vite.config.ts
import { defineConfig } from "vite";
import canoa from "canoa/vite";
export default defineConfig({ plugins: [canoa()], worker: { plugins: () => [canoa()] } });
```

```ts
// preload.ts: pass --preload ./preload.ts to bun run or bun test
import { plugin } from "bun";
import canoa from "canoa/bun";
plugin(await canoa());
```

Maintainers install the pinned development tools with `npm ci --ignore-scripts`
in `npm/canoa`, then run `python3 npm/build.py` to verify checked-in JavaScript
and declarations (`--write` regenerates them). The same assets compile with the
oldest and newest supported TypeScript endpoints. No install script is shipped.

`create-canoa` is the package behind `npm create canoa`. On a terminal it asks for the folder, the template and the
extension that the arguments leave out, then it starts `canoa new`. `python3 -B npm/create-canoa/test/test_create.py`
checks it on a pseudo-terminal.

## The rehearsal of a release

`rehearse.py pack` makes every tarball and the file `SHA256SUMS`, and checks the content, the versions and the mode of
each executable. `rehearse.py install` serves these tarballs from a registry on 127.0.0.1. Then `npm install canoa`
must choose the package of this machine, and `npm create canoa` and `canoa check` must work:

```sh
python3 -B npm/rehearse.py pack dist/tarballs --version 0.1.0 --binary linux-x64=target/release/canoa
python3 -B npm/rehearse.py install dist/tarballs
```

The workflow `packages.yml` does this for the six platforms, each on a machine of its own. It publishes nothing.
The registry names and the publication need a decision of the owner (O1). Each package holds the two license files of
the repository (O2).
