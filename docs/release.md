# Release runbook

How a person prepares, checks and publishes one version of Canoa. The rules are in
[npm-and-vite.md, section 4](../spec/toolchain/npm-and-vite.md) and TOOL9; this page has the commands.

**State.** Nothing was ever published. The workflow `packages.yml` does everything up to the publication: it builds,
smoke tests, packs and installs the packages on six platforms. No workflow has the permission to publish. The owner
must first answer O1 (the npm names), and then do section 1.

## 1. One time, before the first release

Only an owner of `canoalang` can do these:

1. Answer O1: check that the scope `@canoa` and the names `canoa` and `create-canoa` are free, and create the scope.
   Another name changes `npm/prepare.py`, both `package.json` files of `npm/`, `npm/canoa/src/binary.ts` and the
   lookup of the CLI and the editors (npm-and-vite.md, section 3.1).
2. Publish version `0.0.0` of each of the eight packages by hand, with a placeholder content and
   `npm publish --access public --tag placeholder`. A trusted publisher needs a package that exists.
3. On npmjs.com, in the settings of each package: set the trusted publisher to the repository `canoalang/canoa` and the
   workflow of the publication, and choose "Require two-factor authentication and disallow tokens".
4. Protect the tags `v*` of the repository, so that only maintainers can push them.
5. Add the job of section 5 to a workflow that runs on `v*`. Only that job gets `id-token: write` and
   `contents: write`; the others keep `contents: read`.

## 2. Prepare the version

1. Set the version in `Cargo.toml` (`[workspace.package]`), `editors/vscode/package.json` and its
   `package-lock.json`, `editors/zed/extension.toml`, `editors/zed/Cargo.toml` and
   `grammars/tree-sitter-canoa/package.json`. Run `cargo check` in the root and in `editors/zed` to update both
   `Cargo.lock` files. The packages of `npm/` keep `0.0.0`: `npm/prepare.py` writes the version.
2. `python3 ci/check_versions.py` prints the version, or each file that has another one.
3. Update the lines of [STATUS.md](../STATUS.md) and "Install" and "State" of [README.md](../README.md).
4. Commit, push to `main`, and start the macOS tests by hand:

   ```sh
   gh workflow run macos.yml --ref main
   gh workflow run xcode.yml --ref main
   gh run list --event workflow_dispatch --commit "$(git rev-parse HEAD)"
   ```

   The last command must list both; when it does not, somebody pushed in between. A run by hand is red when it gets no
   machine: start it again. The daily run is not enough, because it can be green without a test.
5. Wait until `ci.yml`, these two runs, `packages.yml` and the last `nightly.yml` are green for that commit. Start
   `packages.yml` by hand when the commit did not change `npm/`. A red job stops the release.

## 3. Rehearse on your machine

This proves the packages of one platform without a network:

```sh
cargo build --release --locked -p canoa_cli
python3 -B npm/rehearse.py pack /tmp/canoa-release --version "$(python3 ci/check_versions.py)" \
  --binary linux-x64=target/release/canoa
python3 -B npm/rehearse.py install /tmp/canoa-release
```

`pack` stops when a tarball has a wrong file, mode, version or pin. `install` checks `SHA256SUMS`, installs from a
registry on `127.0.0.1`, creates a project and checks it.

## 4. Tag

```sh
version=$(python3 ci/check_versions.py)
git tag -s "v$version" -m "Canoa $version"
python3 ci/check_versions.py --tag "v$version" && git push origin "v$version"
```

Never move or reuse a tag that was pushed, and never reuse a version: npm refuses it. A mistake gets the next version.

## 5. Publish

The job of the publication runs on a runner of GitHub, with Node 22.14 or later and npm 11.5.1 or later. It takes the
six executables of the build jobs of the same run, never a file from a machine of a person.

1. Check the tag, and pack without `private`. `--public` refuses a release that misses a platform:

   ```sh
   version=$(python3 -B ci/check_versions.py --tag "$GITHUB_REF_NAME")
   python3 -B npm/rehearse.py pack tarballs --public --version "$version" --binary linux-x64=... # and five more
   ```

2. Run the install job of `packages.yml` on these tarballs, on every platform.
3. Stage the six platform packages with `npm stage publish <tarball> --access public`. A person approves them with
   two-factor authentication. The dist-tag is `latest`, or `next` for a version with a pre-release part.
4. Wait until `npm view @canoa/cli-<platform>@<version> version` answers for all six.
5. Do the same with `canoa`, and then with `create-canoa`. This order matters: a user who installs `canoa` must find
   the package of the platform.
6. Create the GitHub Release from the archives that `pack` wrote:

   ```sh
   gh release create "v$version" tarballs/release/* --verify-tag --title "Canoa $version" --notes-file notes.md
   ```

   Add `--prerelease` for a version with a pre-release part.

The executables of macOS are not notarized. A browser marks a downloaded archive, and macOS then refuses the
executable. The notes of the release tell the user to use npm, or `xattr -d com.apple.quarantine canoa`.

## 6. Editors

Follow [editors/README.md](../editors/README.md) to build `dist/editors/canoa-<version>.vsix` and the Zed extension, and
run `editors/tests/`. Both are installed from files: no marketplace has them, and the VS Code package keeps
`"private": true` until the owner has a publisher account.

## 7. Check what a user gets

On a clean machine, or in an empty container of Node 24:

```sh
npm create canoa@latest app -- --template web --ext cn
cd app && npx canoa --version && npx canoa check
npm audit signatures
gh release download "v$version" --dir release && cd release && sha256sum --check SHA256SUMS
```

`npm audit signatures` must report a verified attestation for each package of Canoa. Then change "Install" of
`README.md` to the published commands.

## 8. When something is wrong

- **Before step 5.5**: `canoa` is not published, so no user gets the version. Reject the staged packages, repair, and
  release the next version.
- **After it**: do not unpublish. Point the dist-tag to the last good version with
  `npm dist-tag add canoa@<good> latest` and the same for `create-canoa`, mark the bad version with
  `npm deprecate canoa@<bad> "<reason>, use <good>"`, and release a repaired version.
- **A leaked credential**: remove the trusted publisher of every package on npmjs.com first, then look at the
  provenance of the last versions.
