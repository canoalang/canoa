# A package to publish

A Canoa package is an npm package with a `canoa.json` that has a `name`. There is no registry of Canoa
and no build step: the sources are published, and the project that uses them compiles them.

| File | What it says |
| --- | --- |
| [package.json](package.json) | `name` and `version` on npm; `files`, what goes into the archive; `prepublishOnly`, the checks before each publish |
| [canoa.json](canoa.json) | `name`, the first part of the import (`slug`), and `targets`, the targets that the package promises |
| [src/text.cn](src/text.cn) | the module `slug/text`, with its tests |

A project can use the package only when `targets` has every target of that project. List a target only when
you can test it: `canoa test` needs the tools of each one (Gradle for `kotlin`).

## Create

Copy this folder. Change `name` in `package.json` to your own scope, such as `@ada/slug`, and `name` in
`canoa.json` to the name that people import. Use `export` for Canoa code, and `public` for what native
code calls too. After a change of a `public` signature, run `canoa sync` and commit `.canoa/api/`.

```sh
canoa fmt
canoa check
canoa test
```

To try it in a project before you publish, name the folder in the `canoa.json` of that project:
`"dependencies": { "slug": "../slug" }`.

## Publish

```sh
npm login
npm publish --dry-run   # runs the checks and lists the files: canoa.json must be there
npm publish
```

The scope is your user name on npm, or an organization that you belong to. A package with a scope is
private by default; `publishConfig` in `package.json` makes it public.

A published version cannot change. For the next one, run `npm version patch` (or `minor`, `major`) and
`npm publish` again.

## Use

```sh
canoa add @your-scope/slug
```

This also writes `"slug": "./node_modules/@your-scope/slug"` into the `dependencies` of `canoa.json`:

```canoa
import { slugify } from "slug/text"

export fn main() {
  print(slugify("Hello, World!"))   // hello-world
}
```
