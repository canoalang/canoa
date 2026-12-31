# B-06 · Server functions

**Status.** Proposal, not scheduled. It changes no decision and nothing in 0.1. [README.md](README.md) explains the marks of the samples. [Section 10](#10-what-adoption-would-change) lists the decisions that an adoption would change.

**Origin.** The owner asked for it on 2026-12-28, with the [Server Actions of Next.js](https://nextjs.org/docs/app/guides/server-actions) as the reference. The wish: a function that is written once, anywhere in the application, runs on one of several backends, is an endpoint there with no second declaration, and is called "like a normal async function". On the same day the owner saw three forms and chose the one of this note: the language knows where a function lives, and a library does the rest. The two other forms are in [section 8](#8-alternatives). The owner then answered the open questions of the first text; [section 12](#12-what-the-owner-chose) has the answers. None of this is an adoption.

**Prerequisite.** The language part has none. The card names B-03 because the first library that uses it, Remo, writes its part over the typed endpoint. Remo needs more: [section 9](#9-what-remo-needs).

## Recommendation

1. **Add the modifier `server` to a function.** The language learns one fact: this function lives on that backend. It learns nothing about HTTP, routes or JSON.
2. **Declare the backends once, in `canoa.json`.** A backend has a name, a target, an output folder, the folders that it includes, and the key `transport`, which names the module that carries its calls.
3. **The module of `transport` is ordinary Canoa with functions of agreed names.** `expose` gets each function of the backend when the backend starts. `invoke` stands for the call in every other build. `local`, which a module can leave out, stands for the call inside the backend. Remo writes them over its typed endpoint.
4. **The compiler does one thing.** On the backend of a function it keeps the body and gives the function to `expose`. In every other build it drops the body and writes `invoke` in the place of the call. Each program then holds only what it uses ([section 4.3](#43-what-each-program-holds)).
5. **Choose the backend by the most specific rule:** the name in `server(billing) fn`, then a pattern of `include`, then the default backend.
6. **A call fails with a `Result`.** The type that `invoke` returns decides it, so it is a choice of the module and not a rule of the language. Remo returns `Result<T, ServerError>`, and the caller writes `try await f(x)`.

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
      "target": "rust", "transport": "remo/rpc", "main": "api.cn",
      "out": "backends/api/src/canoa",
      "options": { "url": "/" }
    },
    "billing": {
      "target": "rust", "transport": "remo/rpc", "main": "billing/main.cn",
      "out": "backends/billing/src/canoa",
      "include": ["src/billing/**"],
      "options": { "url": "env:BILLING_URL" }
    }
  },
  "defaultBackend": "api"
}
```

- `backends` names each backend. A name is an identifier. Each backend is one build unit, with one runtime copy (PRJ4, TGT6).
- `target` is a target of the language. `out` is the folder of the generated sources. A crate that the user owns includes the folder, as the Cargo hook of PRJ2 does today; Canoa never owns or edits a manifest (G7).
- `main` is the entry module of the backend, as the key `main` of PRJ1 is for the package. A backend is a program.
- `transport` names a module in the way an import names it. The package of the module stands in the `dependencies` of the package that names it.
- `include` lists path patterns, relative to the file as every path of PRJ1. A `server fn` in a file that a pattern matches lives on this backend.
- `options` holds texts for the module of `transport`. The compiler passes them on and gives them no meaning. [Section 5](#5-what-remo-does-with-it) says how Remo reads `url`.
- `defaultBackend` is the backend of a `server fn` that no pattern and no name places.

### 2.2 The function

<!-- sample: proposed -->
```canoa-proposed
// src/checkout/page.cn, a module of the page
import { Html, button, on, text } from "remo/html"
import { start } from "remo/dom"
import { ServerError } from "remo/rpc"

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
      .Err(error) => match (error.kind) {
        .Unauthorized => goToSignIn(),
        .Unreachable => warn("No connection. Try again."),
        _ => warn(error.message),
      },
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
2. A pattern of `include` that matches the file. A file that the patterns of two backends match is an error.
3. `defaultBackend`.

The patterns and `defaultBackend` place the files of the root package. The errors of this section are in the table at its end.

**A library declares what it needs, and the root gives it.** A package that others use and that holds a `server fn` lists the backends of its functions in its own `canoa.json`, with `target` and `transport` only:

```jsonc
// packages/payments/canoa.json
"backends": { "billing": { "target": "rust", "transport": "remo/rpc" } }
```

`canoa check` can then check the library alone, and it needs nothing else. The rules:

- A `server fn` of a library writes the name of its backend, `server(billing) fn`. A library has no patterns and no default.
- In a package that is checked alone, and in a dependency, a backend holds `target` and `transport` only. `out`, `main`, `include`, `options` and `defaultBackend` are keys of the root package of an application.
- The library lists the package of its transport in its own `dependencies` (PRJ4), and the target of its backend in its `targets`. Every package that is compiled into the build unit of a backend lists the target of that backend.
- The root package of a build has a backend with the same name, the same target and the same module of `transport`.

| Error | Diagnostic (name only) |
| --- | --- |
| A `server fn` that no name, no pattern and no default places. | `server function without a backend` |
| A name, in a declaration or in a condition, that `backends` does not hold. | `unknown backend` |
| A file that the patterns of two backends match. | `file in two backends` |
| A `server fn` of a library without a name. | `server function of a library without a backend name` |
| A backend of a dependency that the root package does not have, or has with another target or transport. | `backend of a dependency not provided` |

## 3. The contract of `transport`

The module of `transport` exports `expose` and `invoke`, and it can export `local`. The names are fixed, and so is the first argument (section 3.1). The types of the input, of the result and of a failure belong to the module.

<!-- sample: proposed -->
```canoa-proposed
// remo/rpc.cn, a sketch
export type Place = { backend: string, module: string, name: string, options: Map<string, string> }

export enum ErrorKind {
  Unreachable, Timeout, BadInput, Unauthorized, Forbidden, NotFound, Conflict, TooMany, Failed,
}
export type ServerError = { kind: ErrorKind, code: string = "", status: int, message: string, path: string = "" }

/// On the backend of the function, once, before `main`.
export fn expose<I extends Json, T extends Json>(
  at: Place,
  run: async (input: I) => Result<T, ServerError>,
) {
  // Remo: keeps a route that reads `I`, calls `run` and writes the result
}

/// In every other build, in the place of the call.
export async fn invoke<I extends Json, T extends Json>(
  at: Place,
  input: I,
): Result<T, ServerError> {
  // Remo: sends `input` to the route of `at`
}

/// On the backend of the function, in the place of a call from the same backend.
export async fn local<I, T>(
  at: Place,
  run: async (input: I) => Result<T, ServerError>,
  input: I,
): Result<T, ServerError> {
  // Remo: calls `run` with the rules of a route, without the network
}
```

### 3.1 What the compiler writes

For `buy` of section 2.2, in the words of the source language. `at` is the record `{ backend: "api", module: "shop/checkout/page", name: "buy", options: Map([["url", "/"]]) }`, and `run` is `async (input: { items: Item[] }) => await buy(input.items)`. The call inside `run` is the call of the body itself; the compiler never rewrites it.

| Build unit | What stands there |
| --- | --- |
| `api`, the home of `buy` | `buy` as written. The start function calls `expose(at, run)`. A call `buy(items)` from code of `api` is `local(at, run, { items: items })`, or the call as written when the module has no `local`. |
| The page, `billing`, a native application | No body. A call `buy(items)` is `invoke(at, { items: items })`. |

- **The first argument** is a record literal: the name of the backend, the module of the function as an import names it, the name of the function, and the `options` of the backend as a map of texts. The module of `transport` gives the record its type, and that type must accept this literal.
- **The input** is one record with a field for each parameter, in the order and with the names of the parameters. A function with no parameter gives `{}`.
- **The type of the input** is the record type of the parameters. The compiler takes it from the signature and gives it to the three functions as the type argument; it is not inferred from the arguments of a call. The other type arguments come from the declared result type. No type is passed as a value.
- **`expose` runs in the start function** of the backend (`cn_main`, MOD3), before `main`, once for each `server fn` of the backend: in the order of the module paths, and inside a module in the order of the file. No code runs at import (MOD8), so this is the place. `expose` returns nothing and is not `async`.
- **`local` is the choice of the module.** With it, a call inside the backend follows the same rules as a call from outside, and only the network is left out. `local` counts when the module exports it for the target of the backend. Otherwise the call is the direct call that the user wrote.
- **The body does not reach the callers.** A build unit that is not the home of a `server fn` drops its body, and then everything that only such bodies use, in every module: [section 4.3](#43-what-each-program-holds). An initializer runs at the first use (VAL8), so a dropped declaration has no effect. A text in the body is not in the bundle of the page.
- **A test program** (MOD4) is built for a target, not for a backend. It keeps the bodies of all the backends of its target and calls them as a backend calls its own. It does not call `expose`. A `server fn` of a backend on another target goes through `invoke`.
- **Each build unit is one program** with one meaning (G1). The split changes where a body runs, never what it computes.

### 3.2 What the compiler checks

For every `server fn` the compiler checks the calls of `expose` and of `local` in the home build unit, and the call of `invoke` in every other build unit, also when no code calls the function. The calls of `invoke` and of `local` must have the declared result type of the function.

| Check | Diagnostic (name only) |
| --- | --- |
| The module of `transport` exists and its package is a dependency. | `transport module not found` |
| The module exports a function `expose` for the target of the backend, and a function `invoke` for the target of every other build unit. Each can stand under `#if`. | `transport module without expose`, `transport module without invoke` |
| None of the three is a `server` function. `invoke` and `local` are `async`, and `expose` is not. The first parameter of each accepts the record of section 3.1. This is checked once for the module, not for each function of the user. | `transport function has a wrong form` |
| The calls of section 3.1 pass the type check. | `server function does not fit its transport` |

The last diagnostic stands at the `server fn` of the user, and never inside the module of `transport`. It names the part that does not fit, and the type error of the call is its note. With the sketch above: a parameter of a function type gives "the input is not `Json`", and a result `Receipt` gives "the result is not `Result<T, ServerError>`".

## 4. The rules of the language

These rules hold for every module of `transport`, because they follow from the two things that the compiler does.

| Rule | Why | Diagnostic (name only) |
| --- | --- | --- |
| A `server fn` is `async`. | A caller in another build waits for it. | `server function must be async` |
| It stands at the top of a module: not in a function, an `impl` or a `test`. In a function it has the form of [section 4.1](#41-a-server-function-in-a-function). | A nested function could capture a local, and the compiler moves the body alone. | `server function not at the top of a module` |
| It is not generic. | `expose` gets one function with one type. | `generic server function` |
| It has no `&` parameter. | The input is a record, and a record holds values. | `server function with a reference parameter` |
| `server` and `extern` do not combine. | An `extern fn` has no body to move. | `server extern function` |

**The body belongs to its backend.** The compiler checks the body for the target of its backend only, as it checks a branch of `#if`. So the body can call code that exists on that target alone. The signature is checked in every build unit. What only such bodies use leaves the other programs too ([section 4.3](#43-what-each-program-holds)). A secret belongs in the environment of the backend, and not in the text of a module.

**Module state.** Each build unit has its own copy of the state of a module, as today. A body uses the copy of its backend: a pool of database connections at the top of a module is right. Nothing is shared between a page and a backend, or between two backends, and a `let` that two of them use directly is an error ([section 4.3](#43-what-each-program-holds)).

**A condition on the backend.** Two backends on one target compile the same modules, so code of `billing` that stands outside of a `server fn` needs a condition. `#if` has the target, the platform and `debug` today (SYN13). It gets two forms, with the spelling of the modifier:

<!-- sample: proposed -->
```canoa-proposed
#if (server(billing)) {
  let gateway = Gateway.connect()   // only in the build of billing
}

#if (server) {
  // every backend; never the page or a native application
}
```

The name alone, `#if (billing)`, is shorter, but a backend can have the name of a target or of a platform. The code of a branch of `server(name)` is checked for the target of its backend, as a body is, and a branch of `server` for the target of every backend.

In a test program both conditions are true for every backend of its target, so two such branches cannot declare one name. `server` is false in the Vite environment `server` (PRJ1, `serverPlatform`): that is the page, rendered on a server, and not a backend.

**Visibility.** A `server fn` can be private, `export` or `public` (MOD2). Visibility says who may call it in the source. What it means for a caller outside of the source is a rule of the module of `transport`.

**The word.** `server` stands after the visibility and before `async`. The order of the grammar today is: attributes and marks, the visibility, `extern`, `async`. It is a word only in this place and in a condition of `#if`: a module, a folder or a variable can keep the name `server`.

### 4.1 A server function in a function

A function that one screen uses can stand where the screen uses it. The owner chose this form on 2026-12-31. The first rule was that it uses no local name. The owner then asked for access to the variables around it, with nothing shared between the programs.

<!-- sample: proposed -->
```canoa-proposed
export fn todoForm(user: string): Html {
  const limit = 100
  const save = server(billing) async (title: string, user: string): Result<int, ServerError> => {
    if (store.length >= limit) {
      return .Err(failure(409, "The list is full."))
    }
    store.push(`${title} by ${user}`)
    return .Ok(store.length)
  }
  return button(text("Save"), on("click", (_) => start(async () => { await save("Buy milk", user) })))
}
```

It is the value of a `const`, a lambda with the word `server` before its `async`. It is the same as a `server fn` at the top of the module, and the rules of this section and of section 2.3 hold for it. These are its own:

| Rule | Why | Diagnostic (name only) |
| --- | --- | --- |
| The body can use a `const` of the function around it. The `const` goes with the body: section 4.3 says when it moves and when both programs have it. | A `const` never changes (VAL2), so a copy is the same value. | |
| A value that exists only in the call around it is a parameter of the server function: a parameter, a `let`, the variable of a loop or of an arm of a `match`, `self`, a type parameter, and a `const` that is made from one of these. | The body runs in another program, which has no such call. What crosses the network is what the parameters say. | `server function captures a local` |
| A `const` that both programs use has an initializer that gives each the same value: no call, no `new`, no `await`. | `const id = randomId()` would be one value on the page and another one on the backend. | `server function captures a local` |
| It gives its result type. | The other program needs the type, and nothing around the lambda gives it. | `server function without a result` |
| A `const` in a function gives it its name. The address is the names around it: `todoForm.save`, or `Box.todoForm.save` in an `impl`. | A route needs a name that a person can read in a log. | `server function without a name` |
| Two of one module do not have the same address. | The transport could not tell them apart. | `server functions with one address` |
| It stands in no other server function, no `test` and no `#if`. | The body around it moves to another program. | `server function not at the top of a module` |

The body can use every declaration and every import of the module, as a body at the top does. The address holds the name of the function around it: when that function gets another name, the route gets another name, as with the name of a `server fn`.

In the example, `limit` is only in the program of `billing`, because only the body uses it. `user` is a parameter: it is another value in each call of `todoForm`.

### 4.2 The rest

Everything else is a rule of the module of `transport`, and the type check of section 3.2 enforces it: which types can cross, what a failure is, what a caller must send.

### 4.3 What each program holds

A server function uses the variables, the functions, the types and the imports around it as any function does. The programs share the source and never the memory. The owner gave the rule on 2026-12-31: what only the server uses is not in the browser, and what only the browser uses is not on the server.

| Program | It holds |
| --- | --- |
| A backend | What its `main`, the bodies of its server functions and the `public` declarations use, in every module. |
| The callers: the page, a native application | The same from their `main` and the `public` declarations. An `export` that no Canoa code uses stays too, because a host in another language can call it. What only a backend or only a test uses does not stay. |

- **The unit is the declaration**, and not the module. One module can hold the query for the backend and the type of its rows for both. An import loses the names that the program does not use.
- **What both use, both have.** Each program has its own copy: a constant, a type, a function that formats a price. The initializer of a `const` runs in each program that uses it.
- **A `let` is state, and two programs cannot share it.** When code of one program and code of another one use the same `let` at the top of a module, the build stops: each would change its own copy, and neither would see the change of the other. Pass the value as a parameter, or declare one for each. The check reads the direct uses. A function that both programs hold can keep a `let`, such as a cache: each program has its own, as with any module.
- **`public` stays in every program.** It is the API for native code (MOD2), and the compiler does not see its callers.
- **Native text** (`rust` and `ts` blocks) at the top of a module goes with the `extern` declarations of that module. In a module with none it goes with any declaration. In a module whose native text a program holds, a declaration that no program uses stays: it can say what the native text needs, as the function `crates` of Remo does, which nothing calls.
- **A test** belongs to the test program, which holds everything.

<!-- sample: proposed -->
```canoa-proposed
import { pool } from "./database"        // only in the backend
import { icon } from "./icons"           // only in the page

const key = "k-1"                        // only in the backend
export type Todo = { id: int, title: string }   // in both

let requests = 0                         // only in the backend: the page does not use it

export server async fn find(id: int): Result<Todo, ServerError> {
  requests += 1
  return await pool().find(key, id)
}

export fn row(todo: Todo): Html {
  return li(icon("todo"), text(todo.title))
}
```

A page that shows `requests` would be an error here. `find` can return it instead.

## 5. What Remo does with it

This section is about Remo. No sentence of it is a rule of the language.

**The route.** `expose` adds `POST /<backend>/<module>/<name>` to a list in the state of its module, with the input as a JSON body and the result as JSON. The name is readable and stable: the backends are deployed apart from their callers, and a foreign client can call the route. Next.js gives each action an opaque identifier that can change between builds; that does not fit two deployments. An input that does not fit its type gets status 400 with the path of the first wrong field, and the function does not run, as with the typed endpoint.

**The routes reach the program in `main`.** An `App` of Remo is a value that `main` makes. So `main` of the backend adds the list to its `App`, with one call of Remo, after the middleware that the functions need. A `main` that forgets the call answers every function with 404. Without `contextStorage` before the routes, `currentContext` is `null` in every body.

**The types.** The sketch asks for `Json`. Two things follow that a user meets soon. A function with nothing to return cannot write `Result<void, ServerError>`: `void` is no type argument, so it returns a small record or a `bool`. And on a Rust backend a parameter or a result cannot hold `i64` or `Bytes` (TYP7, shared native types).

**Every `server fn` is a public endpoint.** Anybody can send any JSON to its route. The types of the input are checked. Who the caller is, and what the caller may do, is checked by the body. The documentation of Remo must say this at the start.

**Who the user is.** The body reads the request that the route serves (`currentContext`, which is `null` outside of its middleware), so the user is never a parameter that a client could invent.

**The address.** Remo reads the option `url` of the backend:

| Form | A page in the browser | A backend, a native application, server rendering under Vite |
| --- | --- | --- |
| a path, `"/"` | relative to the origin of the page | a failure: no origin |
| `"https://..."` | used as written; another origin, see below | used as written |
| `"env:NAME"` | a failure: a browser has no environment (STD4) | read at the first call |

A failure here is `.Err` with the kind `Unreachable` and a message that names the backend. The compiler cannot report it, because an option has no meaning for it. The address stands in `canoa.json` and not in the code, because a page has no environment to read it from. In the sample `billing` has no address for the browser, so the page cannot call `charge`, and `api` calls it.

**What the caller sends.**

- A page and a backend of the same origin: the page sends its cookies by itself. The route needs the content type `application/json`, as the typed endpoint does, and it compares the header `Origin` with the host, as Next.js does. A page of another site can then not call it.
- A page and a backend of another origin: the first version refuses it, and the backend of the page passes the call on, as the sample does.
- A native application and a call between backends have no cookies. One function of Remo sets the headers of a backend when the program starts.

**Another transport.** A backend can change its transport in one line, for example to a module of Remo that keeps one WebSocket open:

```jsonc
"billing": { "target": "rust", "transport": "remo/rpc-socket", ... }
```

No function and no call changes, because every transport of Remo uses the same `ServerError` (section 6).

## 6. Failures

A call of a `server fn` can fail in ways that a local call cannot: no answer comes, or the backend refuses the input. The language has no rule for it. The module of `transport` chooses, in the type that its `invoke` returns, and the type check of section 3.2 then asks the same of every `server fn`.

**Remo returns a `Result`.** The owner chose it. `invoke` returns `Result<T, ServerError>`, and the caller writes `try await buy(items)` or a `match`. This is how every function of Canoa that can fail is called (ERR1), so "like a normal function" holds for a function that can fail.

**The error fits every transport.** `ServerError` has a `kind` and a `status`:

- Over HTTP, `status` is the status of the answer, so every HTTP error has a value, and `kind` follows from it: 400 and 422 are `BadInput`, 401 is `Unauthorized`, 403 `Forbidden`, 404 `NotFound`, 409 `Conflict`, 429 `TooMany`, 408 and 504 `Timeout`, 502 and 503 `Unreachable`, and every other one `Failed`. An answer that the caller cannot read, and a redirect, are `Failed` with the status that came.
- Over a transport that has no status, such as a WebSocket, `status` is 0 and the transport gives the kind.
- When no answer came, on every transport, `status` is 0 and the kind is `Unreachable` or `Timeout`.
- `path` is the place of the first wrong field of the input, as in the typed endpoint. It is not the path of a route.

A caller reads `kind`. Then a change of the transport changes no caller.

**The errors of an application** use the field `code`, a text that the body chooses: `.Err({ kind: .Conflict, code: "card-declined", status: 409, message: "The card was declined." })`. The caller matches on `kind` and, where it must, compares `code`. An enum of the user in the place of `ServerError` would need another type for `invoke`; it waits for a case that `code` cannot serve. Remo sends a returned `.Err` whole, as JSON, with its `status` as the status of the answer, and the caller gets the value that the body returned. `local` gives the same value. Only an answer without such a value, as after `abort`, gets its `kind` from the status.

**The same inside the backend.** The owner asked that everything that works over HTTP works the same in a call inside one backend. That is the reason for `local`. Remo runs the function there under the rules of a route: `abort(401, "sign in first")` in a body is `.Err` with the kind `Unauthorized` for a caller in the same backend, as it is for the page. `abort` of Remo is a trap that ends the handler, and the Rust runtime of Remo stops it at the handler today. `local` stops an `abort` of the function and gives `.Err` with its status. Any other trap goes on to the handler, as today. This needs a new native function in the Rust runtime of Remo, and it holds on Rust only, which is the one target of a backend of Remo (section 9). It is a wider use of the boundary of ERR3 than Remo has today: a library function stops an `abort` in the middle of a task. The request is the one of the caller, so `currentContext` gives the same user. The input is not written as JSON and read again. The middleware does not run a second time: it ran once for the request of the caller, and a second run would count a rate limit twice, write two lines of the log and check the user again. The body sees the context and the user of the request, as over the wire. One difference stays: middleware that stands on the path of the function alone, such as a check of the user for `/api/*`, does not run for a caller in the backend. So a check that must hold for every caller stands in the body, as section 5 asks for every `server fn`. Outside of a request, in `main` or in a spawned task, `currentContext` is `null`, as in any code there.

**The form that was not chosen: a plain result.** `invoke<I, O>(at, input): O`, for `server async fn createOrder(items: Item[]): Order`, called as `await createOrder(items)`. `invoke` has no value for a failure, so it ends with `trap(message)`. That needs no change of ERR2: the kind for `trap(message)` exists. The costs:

- ERR2 opens with "A **trap** is a bug". A lost connection is not a bug.
- ERR3: "Portable code cannot catch a trap." The page cannot try again, and cannot show "sign in first".
- ERR3: "On Swift every trap stops the process, also in a spawned task". An iPhone application without a network would end at its first call.

Because the choice sits in a library, a later module can offer this form for a target where a task boundary can stop a trap, with no change of the language.

## 7. Against B-03

B-03, section 7.1, rejected two things that are near to this.

| B-03 said | Here |
| --- | --- |
| A declaration `endpoint` "adds a word for what an enum and a generic function already do (G4). It would fix one style of HTTP in the grammar." | `server` adds a word. It fixes no style of HTTP, and no HTTP at all: the grammar and the compiler know only that a function lives on a backend. The method, the path, the status and the wire form are code of Remo, and another module can choose a WebSocket. What an enum and a generic function cannot do is to have the body in one build unit and the call in another. That is the one new thing. |
| A generator of clients "brings back the step that CRM-05 removed." | Nothing is generated for the user to keep, and no step is added. The compiler writes a call of a function that the user can read, `invoke` of the module of `transport`. |

The typed endpoint stays, for a path with parameters, a method other than `POST`, and an interface that foreign clients read. The functions of `remo/rpc` are written over it.

## 8. Alternatives

| Alternative | Why not |
| --- | --- |
| **The compiler writes the route and the HTTP call**, with a module `std:server` for the error type, the routes and the sending side. This was the first published form of this note. | The compiler and the standard library would fix a route form, a wire form and an error type for every program: the objection of B-03 in another place. `abort`, the context of a request and the middleware are in Remo, and generated HTTP code could use them only if the compiler named Remo. `std:server` would become a second, smaller Remo. |
| **A declaration `bridge` in the grammar**, with which a library declares the functions, and an attribute on the function of the user. | A new kind of declaration and a new concept for what exported functions with agreed names already do. The owner did not follow it at the first reading. The user would also need an import and an attribute where one word is enough. |
| **Only a library**, with no change of the language. | Section 1: a library cannot drop a body from a build and cannot replace a call. |

### 8.1 The costs of this form

- **Three meanings of `server` near each other.** The modifier and the condition mean a backend. The Vite environment `server` and `serverPlatform` mean the page that is rendered on a server.
- **`local` is not required.** A simple transport, such as the one of the tests or a queue, would only pass the call on. So the rule inside a backend is a promise of each transport, and Remo makes it.
- **Three names are a fixed convention.** Every module of `transport` exports `expose` and `invoke`, and perhaps `local`, with this order of parameters. A fourth need, such as a call when the backend stops, would be a change for all of them.
- **The word `server` is narrow.** The mechanism also fits a queue or a worker: a transport can put the call on a queue. `server fn` reads oddly there. The word stays, because the first use and the wish of the owner is a server.
- **A wrong option is found at run time**, not by the compiler (section 5).
- **One step in `main`.** The routes reach the program only when `main` adds them (section 5). The compiler cannot see a `main` that forgets it.
- **A call inside the backend is not free.** With `local` it passes through the module of `transport`, with a closure and a record for the input.
- **A type error names a library.** "The result is not `Result<T, ServerError>`" needs a good message, or the user reads a rule of Remo as a rule of the language.

### 8.2 The names

The first text had `with`, `mount`, `send` and a top-level key `server`. They changed for these reasons:

| Was | Is | Why |
| --- | --- | --- |
| `with` | `transport` | It says what the module is. |
| `mount` | `expose` | Remo has a function `mount` in `remo/mount` and one in its DOM module. |
| `send` | `invoke` | Remo has a `send` for a WebSocket and for a stream, and `call` belongs to its client. |
| a top-level key `server` | `include` in each backend | `canoa.json` has `serverPlatform`, and Vite has an environment `server`. |
| `remo/functions` | `remo/rpc` | It fits a transport that is not HTTP. The first sketch of the owner had `remo/server`, which exists and is the Rust server. |
| `url` | `options` with `url` | The key of the language has no name of HTTP. |

On 2026-12-28 no function `expose`, `invoke` or `local` and no module `rpc` stood in `canoa-specs/remo/src`.

## 9. What Remo needs

These are needs of Remo, not of the language, so adoption does not wait for them:

- `http.fetch` on Rust, for a call between backends, and on Swift and Kotlin, for a native application. STD4 has the client on TypeScript only. Without it, `invoke` on these targets uses an `extern async fn` with a host file, as `examples/swift` and `examples/kotlin` do today.
- The new module `remo/rpc` for each target that calls. Remo lists `ts` and `rust` today, and each package of a build unit lists every target of the root (PRJ4). A native application needs Remo, or a small package with `invoke` alone, on Swift and Kotlin.
- A backend of Remo is a Rust program: `http.serve` runs on Rust only (STD4). The language allows every target.

## 10. What adoption would change

| Decision | Change |
| --- | --- |
| PRJ1 | The keys `backends` (with `target`, `transport`, `main`, `out`, `include`, `options`) and `defaultBackend`. An unknown key is an error today, and `out` exists only in a target. |
| PRJ4 | One package gives several build units, and a backend has a target that `targets` need not list. Today each package of a build unit lists every target of the root. The module of `transport` is used by modules that do not import it. A dependency can declare backends, and the root package provides them. A package that is compiled into the build unit of a backend lists the target of that backend. |
| MOD3 | The start function of a backend calls `expose` before `main`. |
| MOD4 | Which bodies a test program keeps (section 3.1). |
| TOOL5 | `canoa build`, `canoa run` and `canoa check` choose a build unit, or take all. |
| PRJ2 | The Cargo hook of a backend names its backend and finds the `canoa.json` above its crate. |
| The grammar of a function (`spec/language/grammar.md`) | The word `server`, with an optional name in parentheses, and its place in the order. |
| `#if` (SYN13), its grammar and the checker | The conditions `server` and `server(name)`: a condition is a name or a group today, and the names are a closed list. A configuration of the checker gets a backend. The body of a `server fn` and a branch of `server(name)` are checked for the target of their backend only, and a branch of `server` for the target of every backend. |

STD4 does not change: section 9. ERR2 does not change: section 6.

Rule 4 of the proposals holds: the language part lands on the four targets in one change, with a module of `transport` in the conformance tests that needs no network.

## 11. Layout

One project, with folders for the reader and not for the compiler:

```text
shop/
  canoa.json            targets, backends, defaultBackend
  src/
    domain/             types and rules, for every build unit
    checkout/           the page and its server functions, side by side
    billing/            "include": ["src/billing/**"] of the backend billing
    api.cn              main of the backend api
  backends/
    api/                Cargo.toml, src/lib.rs and src/main.rs of the user; src/canoa/ is generated
    billing/            the same; deployed alone
```

A folder that grows can become a package (PRJ4). The calls stay as they are, the imports get the name of the package, and the pattern names the new folder. The module name of each function changes with it, and so does its route in Remo: both sides are deployed together for that step.

## 12. What the owner chose

On 2026-12-28, after the first text of this form. These are choices for the proposal, not an adoption.

The owner said:

| Question | Choice |
| --- | --- |
| How a call fails in Remo | A `Result`, called with `try await` (section 6). |
| The error type | Every HTTP error, and room for another kind of RPC, such as a WebSocket (section 6). |
| A call inside one backend | Everything that works over HTTP works the same (section 6, `local`). |
| The variables around a server function (2026-12-31) | The body can use them. No program shares one with another, and a program does not hold what only another one uses (section 4.3). |
| The names | Perhaps other names, for some of them. |

The note recommended the rest, and the owner accepted it for the proposal:

| Question | Choice |
| --- | --- |
| The names | Section 8.2. |
| The form of the error type and the function `local` | Sections 3 and 6. |
| The errors of an application | The field `code` now; an enum of the user later (section 6). |
| The middleware in `local` | It does not run a second time (section 6). |
| The condition on the backend | `#if (server(billing))` and `#if (server)` (section 4). |
| `local` | Not required (section 3.1). |
| A library with a `server fn` | It declares its backends, and the root provides them (section 2.3). |
| A backend without `main` | Outside of the first version. A backend is a program. |
| The address | In `canoa.json`, under the neutral key `options` (section 5). |
| A page and a backend of another origin | The first version refuses it (section 5). |
| Two versions in the air | Nothing in the compiler now. Remo answers 400 or 404 with a clear message. Later a build can write a list of the functions with their types, and a tool can compare two releases. |
| Streaming and files | Outside of this note. With a WebSocket transport in view, a note of their own. |

Still open: nothing that the owner must decide before a schedule. The costs of section 8.1 stay.

## 13. Tests and graduation

- **The language**, on the four targets, with a module of `transport` that needs no network. A build without the body is another program, so the test has two: in the calling program `invoke` prints its first argument and the JSON text of the input; in the home program `expose` prints its first argument and calls the function with an input that it reads from the same text. The lines of the two programs must agree, on every pair of targets.
- Error cases for each row of sections 3.2 and 4, one module with `local` and one without, and a library that declares a backend, checked alone and in a root that provides it and in one that does not.
- A check that a build without the body holds no text of it: a unique string in a `server fn`, and one in a module that only its body uses, are absent from the output for the browser. The other way round, a unique string of the page is absent from the output for the backend.
- **Remo:** one page, two backends and a caller on each target that Remo has then, with the contract test of `examples/` as the model; the same `abort` seen from the page and from the same backend; the same calls over two transports.
- Graduation: the CRM (`canoa-specs/canoa-crm`) ported to server functions, with fewer lines than with the typed endpoint and the same tests green. The line counts are to measure.

## 14. The first implementation

The owner asked for an implementation on 2026-12-28, to try the form in practice. It is in the compiler, and it is a first step: the rules of sections 2 to 4 hold for a build, and the list below says what does not hold yet. No decision of [decisions/](../decisions/README.md) changed.

**How it works.** A build has one unit: the targets of `targets`, or one backend.

```sh
canoa build                  # the programs of `targets`: no body of a server function
canoa build --backend api    # the backend `api`: its target, its `main`, its `out`
```

`check`, `run` and `watch` take `--backend` too. A watch of a backend whose name leaves `canoa.json` reports an error and writes nothing. For a unit, a pass reads the text of each module before the compiler does (`crates/canoa_project/src/place.rs`). It keeps or drops the body of each `server fn`, drops what the unit does not hold by section 4.3, and writes the calls of `expose`, `invoke` and `local` after the last line of the module. No line of the source moves, so a diagnostic names the line of the source. A module with an error of syntax is not changed: the compiler reports the error first. A server function in a function (section 4.1) first moves to the end of the module, with a name that the pass gives it (`crates/canoa_project/src/inline.rs`), and then the pass goes on as for any other. The `const` declarations that it uses go into its body. What a unit holds comes from a graph of the declarations of all modules, one for each program, because a condition on the backend gives a module another text in each (`crates/canoa_project/src/reach.rs`). The parser reads `server` and `server(name)` before a function, before a lambda and in a condition, so the formatter keeps them. The editor, `canoa fmt`, `canoa fix` and `canoa test` choose no unit: there every body stays and every call is direct.

**What is there.** The modifier, with and without a name, before a `fn` and before a lambda in a `const` of a function. `backends` and `defaultBackend` in the root `canoa.json`, with `target`, `transport`, `main`, `out`, `include`, `options` and the keys of the target. The choice of the backend by name, by `include` and by `defaultBackend`. The three functions of the transport, with `local` optional. `#if (server)` and `#if (server(name))`, with `#else`. The value `at`, whose `module` is the name of the package, `/`, and the path of the module.

**Examples that run.**

- `examples/server-functions` in this repository: a client on TypeScript, the backend `api` on Rust and the backend `billing` on TypeScript, with a transport that has no network.
- `examples/functions` and `examples/shop` in Remo, with `remo/rpc` over HTTP: a page in the browser calls a backend on Rust, and that backend calls a second one.

**What is not there yet.**

| Rule of this note | State |
| --- | --- |
| One diagnostic for each row of sections 2.3, 3.2 and 4 | Three codes: `server-function-form` (CN5113), `server-function-backend` (CN5114) and `backend-setup` (CN5115). The message says which rule. |
| The form of `expose`, `invoke` and `local` is checked once (section 3.2) | The pass checks that the module has `expose` and `invoke`. The type checker finds the rest, and reports it at a line that the pass wrote, after the last line of the module. |
| A body is checked for the target of its backend only (section 4) | True in a build. In the editor and in `canoa test` every body is read on every target of `targets`. |
| `#if (server)` in a test program holds for the backends of its target | In the editor and in `canoa test` it holds on every target, and its `#else` is not read. |
| `server` in a larger condition, as in `#if (server && debug)` | An error in a build. Put one `#if` inside the other. |
| A library declares its backends (section 2.3) | A `server(name) fn` of a library works when the root has the backend `name`. The key `backends` of a dependency is read and not compared with the root. |
| One command builds every unit | Each unit is one command. |
| The names that the pass writes | They start with `canoa`, as in `canoaInvoke0`, `canoaBody_buy` and `canoaFn0`. A module with a server function cannot declare such a name. |
| A program holds only what it uses (section 4.3) | The graph reads names and not types. A word counts as a use unless the syntax says that it is another name, such as a field or a local variable. Native text can keep a declaration by a word in a comment. So a declaration can stay by mistake. One that left by mistake would be an unknown name, which is an error and not a silent change. An `impl` stays or leaves with its type, with all its methods. |
| Two programs cannot share a `let` (section 4.3) | An error of a build, with the code `server-function-form`. The editor and `canoa test` do not say it. |
| A warning about a name that nothing uses | A build does not give it for a name that code of another program uses. |
| A parameter of a server function | A name with a type, with or without a default value. A pattern and a rest parameter are errors. |
| The result of a server function | A value. A function with no result is an error. |
| A `server fn` inside `#if (rust) { }` | An error. The function stands at the top of the module. |
| `#if (server)` in an `#else #if` chain, and `#if (!server)` | Errors in a build. Put one `#if` inside the other, and use `#else`. |
| A diagnostic shows the line of the source | The line number is right. The text of the line is the one after the pass: a dropped import shows as spaces, and a body in its backend shows the name `canoaBody_…`. An error in the signature of a server function is reported a second time, at a line after the end of the module. When a file with a server function in a function has an error, `check`, `build`, `run` and `watch` report the errors of the sources, so the lines are right; a warning in such a body still names a line after the end of the module. |
| `#if (server)` in a project with no `backends` | Accepted. A build drops the branch. |
| The callers have a Swift target | The `main` of a backend is not in the program of the callers, so the two `main` functions do not meet. |
| A type error in a body, or in what only a backend uses | `canoa check` reads the callers, where this code is not. `canoa check --backend <name>` reads it. |
| The editor reports the errors of this note | Only a build does. |
| `canoa watch --backend` | Tried by hand, with edits of bodies, of the transport and of `canoa.json`. No test of the suite runs a watch with a backend. |
| `local` in Remo (section 5) | `remo/rpc` has no `local`: a call inside the backend is a plain call, so an `abort` in it ends the handler that called. |
