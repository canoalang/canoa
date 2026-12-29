# B-06 · Server functions

**Status.** Proposal, not scheduled. It changes no decision and nothing in 0.1. [README.md](README.md) explains the marks of the samples. [Section 10](#10-what-adoption-would-change) lists the decisions that an adoption would change.

**Origin.** The owner asked for it on 2026-12-28, with the [Server Actions of Next.js](https://nextjs.org/docs/app/guides/server-actions) as the reference. The wish: a function that is written once, anywhere in the application, runs on one of several backends, is an endpoint there with no second declaration, and is called "like a normal async function". On the same day the owner saw three forms and chose the one of this note: the language knows where a function lives, and a library does the rest. The two other forms are in [section 8](#8-alternatives). The choice is not an adoption.

**Prerequisite.** The language part has none. The card names B-03 because the first library that uses it, Remo, writes its part over the typed endpoint. Remo needs more: [section 9](#9-what-remo-needs).

## Recommendation

1. **Add the modifier `server` to a function.** The language learns one fact: this function lives on that backend. It learns nothing about HTTP, routes or JSON.
2. **Declare the backends once, in `canoa.json`.** A backend has a name, a target, an output folder, and the key `with`, which names the module that cares for it.
3. **The module of `with` is ordinary Canoa with two functions of agreed names.** `mount` gets each function of the backend when the backend starts. `send` stands for the call everywhere else. Remo writes them over its typed endpoint.
4. **The compiler does one thing.** On the backend of a function it keeps the body and gives the function to `mount`. In every other build it drops the body and writes `send` in the place of the call. A call inside one backend is a direct call.
5. **Choose the backend by the most specific rule:** the name in `server(billing) fn`, then a path pattern of `canoa.json`, then the default backend.
6. **How a call fails is the choice of the module of `with`**, in the type that `send` returns. For Remo the recommendation is a `Result`. [Section 6](#6-failures) has both forms; the owner decides.

This reverses one row of B-03, section 7.1, which rejected a declaration in the language. [Section 7](#7-against-b-03) says why.

## 1. The problem

With the typed endpoint of today, one call to the server has three parts in three places: the endpoint value in a module that both sides import, the handler on the server, and `call(endpoint, input)` in the client (`canoa-specs/remo/docs/endpoint.md`). The types are checked on both sides. But a new call still means three edits, a name for the endpoint, a path, and a decision about which package holds the contract.

With several backends there is a fourth part: a package for each contract, and a rule that no service imports the code of another.

A reader of the page sees `call(addTodo, { title })`. The owner wants `addTodo(title)`.

A library cannot close this gap alone. It can write the route and the call. It cannot take the body of a function out of the bundle of the page, and it cannot put a call of another function in the place of a call. Only the compiler can do these two things, and they are all that this note asks of it.

## 2. The form

### 2.1 The backends

A proposed `canoa.json`:

```jsonc
{
  "name": "shop",
  "dependencies": { "remo": "./node_modules/remo" },
  "targets": { "ts": { "platform": "browser" } },
  "backends": {
    "api": {
      "target": "rust", "with": "remo/functions", "main": "api.cn",
      "out": "backends/api/src/canoa", "url": "/"
    },
    "billing": {
      "target": "rust", "with": "remo/functions", "main": "billing/main.cn",
      "out": "backends/billing/src/canoa", "url": "env:BILLING_URL"
    }
  },
  "defaultBackend": "api",
  "server": {
    "src/billing/**": "billing"
  }
}
```

- `backends` names each backend. A name is an identifier. Each backend is one build unit, with one runtime copy (PRJ4, TGT6).
- `target` is a target of the language. `out` is the folder of the generated sources. A crate that the user owns includes the folder, as the Cargo hook of PRJ2 does today; Canoa never owns or edits a manifest (G7).
- `main` is the entry module of the backend, as the key `main` of PRJ1 is for the package. A backend is a program.
- `with` names a module in the way an import names it. The package of the module stands in `dependencies`.
- `url` is a text for the module of `with`. The compiler passes it on and gives it no meaning. [Section 5](#5-what-remo-does-with-it) says how Remo reads it.
- `server` maps path patterns of the source folder to a backend. `defaultBackend` is the backend of a `server fn` that no pattern and no name places.

### 2.2 The function

<!-- sample: proposed -->
```canoa-proposed
// src/checkout/page.cn, a module of the page
import { Html, button, on, text } from "remo/html"
import { start } from "remo/dom"
import { ServerError } from "remo/functions"

server async fn buy(items: Item[]): Result<Receipt, ServerError> {
  const user = try signedIn()
  const order = await orders.insert(user, items)
  return await charge(order.id)
}

server(billing) async fn charge(order: int): Result<Receipt, ServerError> {
  const total = try await totalOf(order)
  return await gateway.charge(total)
}

export fn page(items: Item[]): Html {
  const run = async () => {
    match (await buy(items)) {
      .Ok(receipt) => show(receipt),
      .Err(error) => warn(error.message),
    }
  }
  return button(text("Buy"), on("click", (_) => start(run)))
}
```

Nothing else is written: no route, no handler and no client. `buy` runs on `api`. Its call of `charge` goes from `api` to `billing`. The page never sends a price: `charge` takes the number of the order and reads the total on the server.

A call is an ordinary call. The one import, `ServerError`, is a type of Remo, because Remo chose the type of a failure.

### 2.3 Which backend

The most specific rule wins:

1. `server(billing) fn`: the name in the declaration.
2. A pattern of `server` that matches the file. With two matches, the longer pattern; two of one length are an error.
3. `defaultBackend`.

A `server fn` with no backend after these three is an error. So is a name that `backends` does not hold. The patterns of a `canoa.json` place the files of its own package. The names come from the `backends` of the root package of the build.

## 3. The contract of `with`

The module of `with` exports two functions. Their names are fixed. Their types belong to the module.

<!-- sample: proposed -->
```canoa-proposed
// remo/functions.cn, a sketch
export type ServerFunction = { backend: string, module: string, name: string, url: string }
export type ServerError = { status: int, message: string, path: string = "" }

/// On the backend of the function, once, before `main`.
export fn mount<I extends Json, T extends Json>(
  at: ServerFunction,
  run: async (input: I) => Result<T, ServerError>,
) {
  // Remo: adds a route that reads `I`, calls `run` and writes the result
}

/// In every other build, in the place of the call.
export async fn send<I extends Json, T extends Json>(
  at: ServerFunction,
  input: I,
): Result<T, ServerError> {
  // Remo: sends `input` to the route of `at`
}
```

### 3.1 What the compiler writes

For `buy` of section 2.2, in the words of the source language:

| Build unit | What stands there |
| --- | --- |
| `api`, the home of `buy` | `buy` as written. The start function calls `mount({ backend: "api", module: "shop/checkout/page", name: "buy", url: "/" }, async (input: { items: Item[] }) => await buy(input.items))`. |
| The page, `billing`, a native application | No body. A call `buy(items)` is `send({ backend: "api", module: "shop/checkout/page", name: "buy", url: "/" }, { items: items })`, with the record typed as `{ items: Item[] }`. |

- **The first argument** is a record literal with four texts: the name of the backend, the module of the function as an import names it, the name of the function, and the `url` of the backend, or `""`. The module of `with` gives the record its type.
- **The input** is one record with a field for each parameter, in the order and with the names of the parameters. A function with no parameter gives `{}`.
- **The type of the input** is the record type of the parameters. The compiler takes it from the signature and gives it to `mount` and `send` as the type argument; it is not inferred from the arguments of a call. The other type arguments come from the declared result type. No type is passed as a value.
- **`mount` runs in the start function** of the backend (`cn_main`, MOD3), before `main`, once for each `server fn` of the backend: in the order of the module paths, and inside a module in the order of the file. No code runs at import (MOD8), so this is the place. `mount` returns nothing and is not `async`.
- **A call inside one backend is a direct call.** Neither function is used. So server rendering calls `buy` directly, and the same view sends the call from the browser.
- **The body does not reach the callers.** A build unit that is not the home of a `server fn` drops its body, and then the imports and the private declarations of that module that only such bodies use. An initializer runs at the first use (VAL8), so a dropped declaration has no effect. A text in the body is not in the bundle of the page. An `export` declaration of another module stays in every build, used or not: section 4.
- **A test program** (MOD4) is built for a target, not for a backend. It keeps the bodies of all the backends of its target and calls them directly. It does not call `mount`. A `server fn` of a backend on another target goes through `send`.
- **Each build unit is one program** with one meaning (G1). The split changes where a body runs, never what it computes.

### 3.2 What the compiler checks

For every `server fn` the compiler checks the call of `mount` in the home build unit, and the call of `send` in every other build unit, also when no code calls the function. The call of `send` must have the declared result type of the function.

| Check | Diagnostic (name only) |
| --- | --- |
| The module of `with` exists and its package is a dependency. | `backend module not found` |
| It exports a function `mount` for the target of the backend, and a function `send` for the target of every other build unit. Each can stand under `#if`. | `backend module without mount`, `backend module without send` |
| `mount` and `send` are not `server` functions. `send` is `async`, and `mount` is not. | `backend module function has a wrong form` |
| The two calls of section 3.1 pass the type check. | `server function does not fit its backend` |

The last diagnostic stands at the `server fn` of the user, and never inside the module of `with`. It names the part that does not fit, and the type error of the call is its note. With the sketch above: a parameter of a function type gives "the input is not `Json`", and a result `Receipt` gives "the result is not `Result<T, ServerError>`".

## 4. The rules of the language

These rules hold for every module of `with`, because they follow from the two things that the compiler does.

| Rule | Why | Diagnostic (name only) |
| --- | --- | --- |
| A `server fn` is `async`. | A caller in another build waits for it. | `server function must be async` |
| It stands at the top of a module: not in a function, an `impl` or a `test`. | A nested function could capture a local, and the compiler moves the body alone. | `server function not at the top of a module` |
| It is not generic. | `mount` gets one function with one type. | `generic server function` |
| It has no `&` parameter. | The input is a record, and a record holds values. | `server function with a reference parameter` |
| `server` and `extern` do not combine. | An `extern fn` has no body to move. | `server extern function` |

**The body belongs to its backend.** The compiler checks the body for the target of its backend only, as it checks a branch of `#if`. So the body can call code that exists on that target alone. The signature is checked in every build unit. A module that only such bodies import, with `export` declarations for them, is still a module of every build unit: it compiles on every target, or its content stands under a condition, as server code of Remo stands under `#if (rust)` today. A secret belongs in the environment of the backend, not in the text of such a module.

**Module state.** Each build unit has its own copy of the state of a module, as today. A body uses the copy of its backend: a pool of database connections at the top of a module is right. Nothing is shared between a page and a backend, or between two backends.

**A condition on the backend.** Two backends on one target compile the same modules, so code of `billing` that stands outside of a `server fn` needs a condition. `#if` has the target, the platform and `debug` today (SYN13). A form such as `#if (backend == billing)` is to design.

**Visibility.** A `server fn` can be private, `export` or `public` (MOD2). Visibility says who may call it in the source. What it means for a caller outside of the source is a rule of the module of `with`.

**The word.** `server` stands after the visibility and before `async`. The order of the grammar today is: attributes and marks, the visibility, `extern`, `async`. It is a word only in this place: a module, a folder or a variable can keep the name `server`.

Everything else is a rule of the module of `with`, and the type check of section 3.2 enforces it: which types can cross, what a failure is, what a caller must send.

## 5. What Remo does with it

This section is about Remo. No sentence of it is a rule of the language.

**The route.** `mount` adds `POST /<backend>/<module>/<name>` to a list in the state of its module, with the input as a JSON body and the result as JSON. The name is readable and stable: the backends are deployed apart from their callers, and a foreign client can call the route. Next.js gives each action an opaque identifier that can change between builds; that does not fit two deployments. An input that does not fit its type gets status 400 with the path of the first wrong field, and the function does not run, as with the typed endpoint.

**The routes reach the program in `main`.** An `App` of Remo is a value that `main` makes. So `main` of the backend adds the list to its `App`, with one call of Remo, after the middleware that the functions need. A `main` that forgets the call answers every function with 404. Without `contextStorage` before the routes, `currentContext` is `null` in every body.

**The types.** The sketch asks for `Json`. Two things follow that a user meets soon. A function with nothing to return cannot write `Result<void, ServerError>`: `void` is no type argument, so it returns a small record or a `bool`. And on a Rust backend a parameter or a result cannot hold `i64` or `Bytes` (TYP7, shared native types).

**Every `server fn` is a public endpoint.** Anybody can send any JSON to its route. The types of the input are checked. Who the caller is, and what the caller may do, is checked by the body. The documentation of Remo must say this at the start.

**Who the user is.** The body reads the request that the route serves (`currentContext`, which is `null` outside of its middleware), so the user is never a parameter that a client could invent.

**The address.** Remo reads the `url` of the backend:

| Form | A page in the browser | A backend, a native application, server rendering under Vite |
| --- | --- | --- |
| a path, `"/"` | relative to the origin of the page | a failure: no origin |
| `"https://..."` | used as written; another origin, see below | used as written |
| `"env:NAME"` | a failure: a browser has no environment (STD4) | read at the first call |

A failure here is `.Err` with status 0 and a message that names the backend. The compiler cannot report it, because `url` has no meaning for it. In the sample `billing` has no address for the browser, so the page cannot call `charge`, and `api` calls it.

**What the caller sends.**

- A page and a backend of the same origin: the page sends its cookies by itself. The route needs the content type `application/json`, as the typed endpoint does, and it compares the header `Origin` with the host, as Next.js does. A page of another site can then not call it.
- A page and a backend of another origin: the cookies of the page do not go there, and the backend must allow the origin. The first version can refuse it and let the backend of the page pass the call on, as the sample does.
- A native application and a call between backends have no cookies. One function of Remo sets the headers of a backend when the program starts.

## 6. Failures

A call of a `server fn` can fail in ways that a local call cannot: no answer comes, or the backend refuses the input. The language has no rule for it. The module of `with` chooses, in the type that its `send` returns, and the type check of section 3.2 then asks the same of every `server fn`. For Remo there are two forms.

**A. A `Result` (recommended).** `send` returns `Result<T, ServerError>`, as in the sketch. The caller writes `try await buy(items)` or a `match`. A failure of the call arrives as `.Err`, with status 0 when no answer came. This is how every function of Canoa that can fail is called (ERR1), so "like a normal function" holds for a function that can fail.

**B. A plain result.** `send<I, O>(at, input): O`, for `server async fn createOrder(items: Item[]): Order`, called as `await createOrder(items)`. `send` has no value for a failure, so it ends with `trap(message)`. That needs no change of ERR2: the kind for `trap(message)` exists. The costs:

- ERR2 opens with "A **trap** is a bug". A lost connection is not a bug.
- ERR3: "Portable code cannot catch a trap." The page cannot try again, and cannot show "sign in first".
- ERR3: "On Swift every trap stops the process, also in a spawned task". An iPhone application without a network would end at its first call.

In a page, `start` of Remo runs the work in a task; a trap ends the task, the error goes to the console, and the page goes on. The user sees nothing.

Form B is what the owner first asked for. The recommendation is A, for the three costs. Because the choice sits in a library, a later module can offer B for a target where a task boundary can stop a trap, with no change of the language.

**`abort` in a body.** `abort` of Remo is a trap that ends the handler. Over the wire it arrives as `.Err` with its status. In a direct call on the same backend nothing can catch it, so it ends the request of the caller with that status. A body that wants the same result on both ways returns `.Err`, as `signedIn` does in the sample.

## 7. Against B-03

B-03, section 7.1, rejected two things that are near to this.

| B-03 said | Here |
| --- | --- |
| A declaration `endpoint` "adds a word for what an enum and a generic function already do (G4). It would fix one style of HTTP in the grammar." | `server` adds a word. It fixes no style of HTTP, and no HTTP at all: the grammar and the compiler know only that a function lives on a backend. The method, the path, the status and the wire form are code of Remo, and another library can choose other ones. What an enum and a generic function cannot do is to have the body in one build unit and the call in another. That is the one new thing. |
| A generator of clients "brings back the step that CRM-05 removed." | Nothing is generated for the user to keep, and no step is added. The compiler writes a call of a function that the user can read, `send` of the module of `with`. |

The typed endpoint stays, for a path with parameters, a method other than `POST`, and an interface that foreign clients read. `mount` and `send` of Remo are written over it.

## 8. Alternatives

| Alternative | Why not |
| --- | --- |
| **The compiler writes the route and the HTTP call**, with a module `std:server` for the error type, the routes and the sending side. This was the first published form of this note. | The compiler and the standard library would fix a route form, a wire form and an error type for every program: the objection of B-03 in another place. `abort`, the context of a request and the middleware are in Remo, and generated HTTP code could use them only if the compiler named Remo. `std:server` would become a second, smaller Remo. |
| **A declaration `bridge` in the grammar**, with which a library declares the two functions, and an attribute on the function of the user. | A new kind of declaration and a new concept for what two exported functions with agreed names already do. The owner did not follow it at the first reading. The user would also need an import and an attribute where one word is enough. |
| **Only a library**, with no change of the language. | Section 1: a library cannot drop a body from a build and cannot replace a call. |

### 8.1 The costs of this form

- **Two names are a fixed convention.** Every library that cares for a backend exports `mount` and `send`, with this order of parameters. A third need, such as a call when the backend stops, would be a change for all of them.
- **The word `server` is narrow.** The mechanism also fits a queue or a worker: a module of `with` can put the call on a queue. `server fn` reads oddly there. The word stays, because the first use and the wish of the owner is a server.
- **A wrong `url` is found at run time**, not by the compiler (section 5).
- **One step in `main`.** The routes reach the program only when `main` adds them (section 5). The compiler cannot see a `main` that forgets it.
- **Names that exist.** Remo has a function `mount` in `remo/mount` and one in its DOM module, a function `send` for streams, and a module `remo/server` for the Rust server. They are in other modules, so nothing breaks, but the reader meets each name twice. In `canoa.json` the key `server` would stand beside `serverPlatform`, and Vite has an environment `server`.
- **A direct call skips `mount`.** Inside one backend the checks of Remo do not run: no check of the input, no middleware. The caller is code of the same program, so this is right, but it is a difference to know.
- **A type error names a library.** "The result is not `Result<T, ServerError>`" needs a good message, or the user reads a rule of Remo as a rule of the language.

## 9. What Remo needs

These are needs of Remo, not of the language, so adoption does not wait for them:

- `http.fetch` on Rust, for a call between backends, and on Swift and Kotlin, for a native application. STD4 has the client on TypeScript only. Without it, `send` on these targets uses an `extern async fn` with a host file, as `examples/swift` and `examples/kotlin` do today.
- A new module, here `remo/functions`, for each target that calls. Remo lists `ts` and `rust` today, and each package of a build unit lists every target of the root (PRJ4). A native application needs Remo, or a small package with `send` alone, on Swift and Kotlin.
- A backend of Remo is a Rust program: `http.serve` runs on Rust only (STD4). The language allows every target.

## 10. What adoption would change

| Decision | Change |
| --- | --- |
| PRJ1 | The keys `backends` (with `target`, `with`, `main`, `out`, `url`), `defaultBackend` and `server`. An unknown key is an error today, and `out` exists only in a target. |
| PRJ4 | One package gives several build units, and a backend has a target that `targets` need not list. Today each package of a build unit lists every target of the root. The module of `with` is used by modules that do not import it. |
| MOD3 | The start function of a backend calls `mount` before `main`. |
| MOD4 | Which bodies a test program keeps (section 3.1). |
| TOOL5 | `canoa build`, `canoa run` and `canoa check` choose a build unit, or take all. |
| PRJ2 | The Cargo hook of a backend names its backend and finds the `canoa.json` above its crate. |
| The grammar of a function (`spec/language/grammar.md`) | The word `server`, with an optional name in parentheses, and its place in the order. |
| `#if` (SYN13) and the checker | A condition on the backend. The body of a `server fn` is checked for the target of its backend only. |

STD4 does not change: section 9. ERR2 does not change: section 6.

Rule 4 of the proposals holds: the language part lands on the four targets in one change, with a module of `with` in the conformance tests that needs no network.

## 11. Layout

One project, with folders for the reader and not for the compiler:

```text
shop/
  canoa.json            targets, backends, defaultBackend, server
  src/
    domain/             types and rules, for every build unit
    checkout/           the page and its server functions, side by side
    billing/            "src/billing/**": "billing"
    api.cn              main of the backend api
  backends/
    api/                Cargo.toml, src/lib.rs and src/main.rs of the user; src/canoa/ is generated
    billing/            the same; deployed alone
```

A folder that grows can become a package (PRJ4). The calls stay as they are; the imports get the name of the package, and the pattern moves into the `canoa.json` of that package.

## 12. Open questions for the owner

1. **Failures in Remo.** Form A or form B of section 6. This is the main question.
2. **The error type of form A.** `ServerError` alone, or also an enum of the user with a case for it. The second needs another type for `send`.
3. **`abort` in a direct call** (section 6): leave it, or let Remo offer one function for both ways.
4. **The names.** `server`, `mount`, `send`, the keys `with` and `server` in `canoa.json`, and the module of Remo (section 8.1).
5. **A backend without `main`**, as a library that a native host starts. It has no start function, so `mount` has no place. Outside of the first version.
6. **The address.** Whether `url` stays in `canoa.json`, becomes a key with a neutral name for any text of the module of `with`, or moves into the code of the program.
7. **A page and a backend of another origin** (section 5).
8. **Two versions in the air.** A page of yesterday calls a backend of today. In Remo the route keeps its name and a wrong input gets 400. Whether a tool should record the functions of a release and warn about a change is to decide.
9. **Streaming and files.** A result that arrives in parts, and an upload, are outside this note.

## 13. Tests and graduation

- **The language**, on the four targets, with a module of `with` that needs no network. A build without the body is another program, so the test has two: in the calling program `send` prints its first argument and the JSON text of the input; in the home program `mount` prints its first argument and calls the function with an input that it reads from the same text. The lines of the two programs must agree, on every pair of targets.
- Error cases for each row of sections 3.2 and 4.
- A check that a build without the body holds no text of it: a unique string in a `server fn` is absent from the output for the browser.
- **Remo:** one page, two backends and a caller on each target that Remo has then, with the contract test of `examples/` as the model.
- Graduation: the CRM (`canoa-specs/canoa-crm`) ported to server functions, with fewer lines than with the typed endpoint and the same tests green. The line counts are to measure.
