# B-06 · Server functions

**Status.** Proposal, not scheduled. It changes no decision and nothing in 0.1. [README.md](README.md) explains the marks of the samples. [Section 9](#9-what-adoption-would-change) lists the decisions that an adoption would change.

**Origin.** The owner asked for it on 2026-12-28, with the [Server Actions of Next.js](https://nextjs.org/docs/app/guides/server-actions) as the reference. The wish: a function that is written once, anywhere in the application, runs on one of several backends, is an endpoint there with no second declaration, and is called "like a normal async function". The owner liked a first sketch on the same day. That is not an adoption, and a review after it changed the sketch in one point that the owner has not seen: the handling of failures ([section 5](#5-failures)).

**Prerequisite.** B-03, and `http.fetch` on Rust, Swift and Kotlin: STD4 has the client on TypeScript only, and a call from a backend or from a native application needs it.

## Recommendation

1. **Add the modifier `server` to a function.** The body of a `server fn` runs on a backend. Every other place gets a function with the same signature that sends the call over HTTP. The call site is an ordinary call.
2. **Declare the backends once, in `canoa.json`.** A backend has a name, a target, an output folder and an address. One project can have several, and each is deployed alone.
3. **Choose the backend by the most specific rule:** the name in `server(billing) fn`, then a path pattern of `canoa.json`, then the default backend.
4. **A server function returns a `Result`**, and the caller writes `try await f(x)`, as for every function of Canoa that can fail. The form with a plain result, which the owner asked for, needs a trap, and a trap cannot be caught and stops a Swift program. Section 5 gives both forms; the owner decides.
5. **Build it on the typed endpoint of [B-03](B-03-api-contracts-and-nuclo.md).** The endpoint stays the lower layer and the way to write a REST interface for foreign clients.

This reverses one row of B-03, section 7.1, which rejected a declaration in the language. [Section 7](#7-against-b-03) says why.

## 1. The problem

With the typed endpoint of today, one call to the server has three parts in three places: the endpoint value in a module that both sides import, the handler on the server, and `call(endpoint, input)` in the client (`canoa-specs/remo/docs/endpoint.md`). The types are checked on both sides. But a new call still means three edits, a name for the endpoint, a path, and a decision about which package holds the contract.

With several backends there is a fourth part: a package for each contract, and a rule that no service imports the code of another.

A reader of the page sees `call(addTodo, { title })`. The owner wants `addTodo(title)`.

## 2. The form

### 2.1 The backends

A proposed `canoa.json`:

```jsonc
{
  "name": "shop",
  "targets": { "ts": { "platform": "browser" } },
  "backends": {
    "api":     { "target": "rust", "out": "backends/api/src/canoa",     "url": "/" },
    "billing": { "target": "rust", "out": "backends/billing/src/canoa", "url": "env:BILLING_URL" }
  },
  "defaultBackend": "api",
  "server": {
    "src/billing/**": "billing"
  }
}
```

- `backends` names each backend. `target` is `rust` in the first version: `http.serve` runs on Rust only (STD4). `out` is the folder of its generated sources. Each backend is one build unit, with one runtime copy (PRJ4, TGT6). A crate that the user owns includes the folder, as the Cargo hook of PRJ2 does today; the compiler writes no manifest (G7).
- `server` maps path patterns of the source folder to a backend. `defaultBackend` is the backend of a `server fn` that no pattern and no name places.
- `url` is where a caller finds the backend:

| Form | A page in the browser | A backend, a native application |
| --- | --- | --- |
| a path, `"/"` | relative to the origin of the page | an error: no origin |
| `"https://..."` | used as written; another origin, see [section 6](#6-what-the-caller-sends) | used as written |
| `"env:NAME"` | an error: a browser has no environment (STD4) | read when the program starts |

A backend can give two forms, one for the browser and one for the others. Its spelling is to design. In the sample, `billing` has no address for the browser, so the page cannot call it: the compiler says so, and `api` calls it.

### 2.2 The function

<!-- sample: proposed -->
```canoa-proposed
// src/checkout/page.cn, a module of the page
import { Html, button, on, text } from "remo/html"
import { start } from "remo/dom"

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

### 2.3 Which backend

The most specific rule wins:

1. `server(billing) fn`: the name in the declaration.
2. A pattern of `server` that matches the file. With two matches, the longer pattern.
3. `defaultBackend`.

A `server fn` with no backend after these three is an error. So is a name that `backends` does not hold. The patterns of a `canoa.json` place the files of its own package; the names come from the `backends` of the root package of the build.

## 3. What the compiler emits

A project with backends has one build unit for each backend and one for each target of `targets`. Every build unit sees the same modules.

| Build unit | A `server fn` of this backend | A `server fn` of another backend |
| --- | --- | --- |
| The backend | the function, as written, and a route for it | a function with the same signature that sends the call |
| A target of `targets` (the page, a native application) | a function with the same signature that sends the call | the same |

- **The route** is `POST /<backend>/<module path>/<name>`, with the arguments as a JSON record and the result as JSON. The name is readable and stable: the backends are deployed apart from their callers, and a foreign client can call the route. Next.js gives each action an opaque identifier that changes between builds; that does not fit two deployments.
- **A call inside one backend is a direct call**, with no HTTP. So server rendering calls the function directly, and the same view sends the call from the browser.
- **The body does not reach the callers.** A build unit that only calls a `server fn` drops its body, and then every import and every declaration that only such bodies use, with their initializers. A secret in a `server fn` is not in the bundle of the page.
- **The input is checked on arrival**, as the typed endpoint checks it: a value that does not fit the types gets status 400 with the path of the first wrong field, and the body does not run.
- **Native names.** On Swift and Kotlin the function is an `async` function and a `suspend` function, under the rules of MOD5 and FFI9 for a `public` declaration.

### 3.1 The runtime

The compiler cannot emit a call of Remo: Remo is a library. So the generated code uses a small module of the standard library, here `std:server`, with three things:

- the type `ServerError`, a record `{ status: int, message: string, path: string }`, with `status` 0 when no answer came;
- `routes()`, the routes of the backend that is being built, as values that a server mounts: `http.serve` directly, or `App` of Remo;
- the sending side, over `http.fetch`, and the one place that sets the address and the headers of a backend.

Remo keeps what it has: `abort`, `currentContext`, `start`, the middleware. The names of `std:server` are sketches.

## 4. Rules

| Rule | Diagnostic (name only) |
| --- | --- |
| A `server fn` is `async` and stands at the top of a module. A nested one could capture a local, and a local cannot cross the wire. | `server function must be async`, `server function inside a function` |
| Its parameters and its result are types that JSON can hold: the same list as the props of an island. No function, no foreign type, no `&` parameter. | `server function type cannot cross the wire` |
| Its result is a `Result` whose error can hold a `ServerError` (section 5). | `server function must return a Result` |
| A generic `server fn` is an error. A route has one type. | `generic server function` |
| `server` and `extern` do not combine. | `server extern function` |
| A call needs an address that the caller can use (section 2.1). | `backend has no address for this caller` |

**Module state.** Each build unit has its own copy of the state of a module, as today. A body uses the copy of its backend: a pool of database connections at the top of a module is right. Nothing is shared between a page and a backend, or between two backends, and the documentation must say so. Two backends on Rust compile the same modules, so code of `billing` that stands outside of a `server fn` needs a condition on the backend. `#if` has the target only; a form such as `#if (backend == billing)` is to design.

**Visibility.** A `server fn` can be private, `export` or `public` (MOD2). Visibility says who may call it in the source. It does not close the route.

**Every `server fn` is a public endpoint.** Anybody can send any JSON to its route. The types of the input are checked. Who the caller is, and what the caller may do, is checked by the body. The documentation must say this at the start.

**The word.** `server` stands after the visibility and before `async` (the order of the grammar is attributes and marks, the visibility, `extern`, `async`). It is a word only in this place: a module, a folder or a variable can keep the name `server`.

## 5. Failures

A call of a `server fn` can fail in ways that a local call cannot: no answer comes, or the backend refuses the input. The two possible forms:

**A. A `Result` (recommended).** The error type is `ServerError`, or an enum with one case that holds a `ServerError`; the exact rule is an open question. The caller writes `try await buy(items)` or a `match`. A failure of the call arrives as `.Err`, with status 0 when no answer came. This is how every function of Canoa that can fail is called (ERR1), so "like a normal function" holds for a function that can fail.

**B. A plain result.** `server async fn createOrder(items: Item[]): Order`, called as `await createOrder(items)`. A failure of the call can then only be a trap, of a new kind `canoa: trap: server call failed`. The costs:

- ERR2 opens with "A **trap** is a bug", and says that the language has no trap on `await`. A lost connection is not a bug.
- ERR3: "Portable code cannot catch a trap." The page cannot try again, and cannot show "sign in first".
- ERR3: "On Swift every trap stops the process, also in a spawned task." An iPhone application without a network would end at its first call.
- In a page, `start` of Remo ends the task and writes the failure to the console. The user sees nothing.

Form B is what the owner asked for and what the first sketch showed. The recommendation is A, for the three costs above. A middle way is possible later: B on a target where a task boundary can stop the trap, when ERR3 has such a boundary.

**`abort` in a body.** `abort` of Remo is a trap that ends the handler. Over the wire it arrives as `.Err` with its status. In a direct call on the same backend nothing can catch it, so it ends the request of the caller with that status. A body that wants the same result on both ways returns `.Err`, as `signedIn` does in the sample. Whether the direct call should turn `abort` into `.Err` too is an open question.

## 6. What the caller sends

- **Who the user is.** The body reads the request that the route serves (`currentContext` of Remo, which is `null` outside of its middleware), so the user is never a parameter that a client could invent.
- **A page and a backend of the same origin.** The page sends its cookies by itself. The route needs the content type `application/json`, as the typed endpoint does, and it compares the header `Origin` with the host, as Next.js does. A page of another site can then not call it.
- **A page and a backend of another origin.** The cookies of the page do not go there, and the backend must allow the origin. This is to design; the first version can refuse it and let the backend of the page pass the call on, as the sample does.
- **A native application and a call between backends** have no cookies. One place sets the address and the headers of a backend when the program starts (section 3.1).

## 7. Against B-03

B-03, section 7.1, rejected two things that are near to this.

| B-03 said | Here |
| --- | --- |
| A declaration `endpoint` "adds a word for what an enum and a generic function already do (G4). It would fix one style of HTTP in the grammar." | `server` adds a word too. It names no method, no path and no status: those belong to the runtime, and can change with no change of the grammar. What a function cannot do alone is to have its body in one build unit and its call in another. That is the one new thing. |
| A generator of clients "brings back the step that CRM-05 removed." | No file is generated for the user to keep, and no step is added. The function with the same signature is output of the compiler, like every other output. |

The typed endpoint stays, for a path with parameters, a method other than `POST`, and an interface that foreign clients read.

## 8. Layout

One project, with folders for the reader and not for the compiler:

```text
shop/
  canoa.json            targets, backends, defaultBackend, server
  src/
    domain/             types and rules, for every build unit
    checkout/           the page and its server functions, side by side
    billing/            "src/billing/**": "billing"
  backends/
    api/                Cargo.toml and main.rs of the user; src/canoa/ is generated
    billing/            the same; deployed alone
```

A folder that grows can become a package (PRJ4). The calls stay as they are; the imports get the name of the package, and the pattern moves into the `canoa.json` of that package.

## 9. What adoption would change

| Decision | Change |
| --- | --- |
| PRJ1 | The keys `backends`, `defaultBackend` and `server`; an unknown key is an error today. `out` exists only in a target today. |
| PRJ4 | One package gives several build units, and a backend has a target that `targets` does not list. Today each package of a build unit lists every target of the root. |
| STD4 | `http.fetch` on Rust, Swift and Kotlin; the module `std:server`. |
| SYN, the grammar of a function | The word `server` and its place. |
| ERR2 | Only with form B: a new kind of trap. |
| `#if` | A condition on the backend. |

Rule 4 of the proposals holds: the calling side lands on the four targets in one change. The side that runs the body starts on Rust.

## 10. Open questions for the owner

1. **Failures.** Form A or form B of section 5. This is the main question.
2. **The error type of form A.** `ServerError` alone, or also an enum with a case for it.
3. **`abort` in a direct call** (section 5).
4. **The word.** `server fn` and `server(name) fn`, or an attribute, or a mark for a whole file.
5. **The address:** the spelling of two forms for one backend, and the place that sets the headers.
6. **A page and a backend of another origin** (section 6).
7. **Two versions in the air.** A page of yesterday calls a backend of today. The route keeps its name and a wrong input gets 400. Whether the compiler should record the routes of a release and warn about a change is to decide.
8. **Streaming and files.** A result that arrives in parts, and an upload, are outside this note.

## 11. Tests and graduation

- A conformance project with one page, two backends and a caller on each of the four targets. The same calls must print the same lines, as the contract test of `examples/` does.
- Error cases for each row of section 4.
- A check that the bundle of the page holds no text of a body: a unique string in a `server fn` is absent from the output for the browser.
- Graduation: the CRM (`canoa-specs/canoa-crm`) ported to server functions, with fewer lines than with the typed endpoint and the same tests green. The line counts are to measure.
