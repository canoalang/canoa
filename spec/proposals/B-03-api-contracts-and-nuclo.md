# B-03 · Shared API contracts and Nuclo ergonomics

**Status.** Proposal, not scheduled. It changes no decision and nothing in 0.1. [README.md](README.md) explains the marks of the samples.

**Prerequisite.** The card asks for CRM-05. The card of CRM-05 reports its work as done, but the dispatcher lists it as not integrated, because CRM-03 and CRM-04 are missing. The measurements of [section 8](#8-the-measurement-plan) need a pinned revision of the CRM after that. The comparison below reads the CRM as it stands on 2026-12-22.

## Recommendation

1. **Ship a typed endpoint as a library helper.** 51 lines of Canoa of today do it on four targets, with no change of the language. Start it in the CRM or in `examples/shared`. Move it into a package only after a second program uses it.
2. **Make two small language changes for Nuclo**, each on its own: foreign types in signatures ([B-01](B-01-value-and-interop.md#a-foreign-types-in-signatures)), and a quoted key in an object literal that goes to foreign code.
3. **Reject an `endpoint` declaration in the language**, a generator of clients, and a two-way binding between a field and an input.
4. **Keep the binary codec an experiment.** JSON stays the wire. The experiment has a stop rule.

| Item of the card | Section |
| --- | --- |
| The CRM against a typed endpoint and Nuclo bindings | [1](#1-the-problem), [2](#2-the-typed-endpoint), [6](#6-nuclo) |
| Library helpers apart from language changes | [7](#7-library-or-language) |
| Wire compatibility, schema evolution, a backward-compatibility scenario | [4](#4-wire-compatibility-and-evolution), [4.2](#42-a-scenario) |
| Error handling | [3](#3-errors) |
| Optional binary codec experiment | [5](#5-the-binary-codec-experiment) |
| End-to-end Deal example, malformed request | [2.1](#21-the-deal-example-end-to-end), [3](#3-errors) |
| Measurement plan for boilerplate and bundle size | [8](#8-the-measurement-plan) |

## 1. The problem

The CRM shares one type, `Deal`, between its page and its server (`canoa-specs/canoa-crm/app/model.cn`). It shares nothing else of the contract. The operation is a string on both sides, and each side has its own list of the legal ones:

| Part of the contract | Client (`client.cn`) | Server (`server.cn`, `store.cn`) |
| --- | --- | --- |
| The operation | `exchange("GET")`, `"POST"`, `"PUT"`, `"DELETE"` | a `Set` of four strings, a `match` with `_`, four tests `method == ...` |
| The answer | `readDeals(text)` | `http.Response.json(200, rows)` |
| The error | the body as text | `{ status, message }` as text |

A typing error in the operation passes `canoa check`:

<!-- sample: today run -->
```canoa
import * as http from "std:http"

fn request(method: string): http.Request {
  const headers = http.Headers([])
  return { method: method, path: "/api/deals", query: "", headers: headers, body: "{}".bytes() }
}

fn answer(asked: http.Request): http.Response {
  return match (asked.method) {
    "GET" => http.Response.text(200, "[]"),
    "POST" => http.Response.text(200, "saved"),
    _ => http.Response.text(405, "unknown method"),
  }
}

export fn main() {
  print(answer(request("POST")).status)
  print(answer(request("PSOT")).status)
}
```

```text
200
405
```

The user sees the mistake as an error message in the page. Two more costs of the CRM:

- **The place of an error is lost.** `prepare` maps every `JsonError` to one text, "Formato de negócio inválido.", with status 422. The path of the wrong field, which the decoder knows, goes nowhere.
- **The tests write the contract again.** `tests/http.ts` holds a second client in TypeScript, and `tests/ui.test.ts` builds the answers of `fetch` by hand.

`examples/shared` stands between the two. It has one function for each call (`addTodo(title): Call`), so a client cannot misspell a method. The server still matches on method and path text, and [`contract.cn`](../../examples/shared/src/contract.cn) with [`contract.txt`](../../examples/shared/contract.txt) keeps the two equal by a test.

## 2. The typed endpoint

An endpoint is a value with three types: the question, the answer and the refusal. The record holds only a path. The question is an `enum`, so a `match` on the server is complete or does not compile.

### 2.1 The Deal example, end to end

Three modules of today. `endpoint.cn` is the helper, and it knows nothing about deals:

<!-- sample: today file endpoint.cn -->
```canoa
import * as http from "std:http"
import * as json from "std:json"

/** One address of a server: `Q` is the question, `A` the answer and `E` the refusal. */
export type Endpoint<Q extends Json, A extends Json, E extends Json> = { path: string }

export enum CallError<E> { Refused(error: E), Protocol(status: int, problem: string) }

export fn ask<Q extends Json, A extends Json, E extends Json>(
  to: Endpoint<Q, A, E>,
  question: Q,
): http.Request {
  const headers = http.Headers([["content-type", "application/json"]])
  return {
    method: "POST",
    path: to.path,
    query: "",
    headers: headers,
    body: json.encode(question).bytes(),
  }
}

export async fn answer<Q extends Json, A extends Json, E extends Json>(
  to: Endpoint<Q, A, E>,
  request: http.Request,
  handle: async (question: Q) => Result<A, E>,
  malformed: (error: json.JsonError) => E,
  status: (error: E) => int,
): http.Response {
  const result = match (request.json<Q>()) {
    .Ok(question) => await handle(question),
    .Err(error) => .Err(malformed(error)),
  }
  return match (result) {
    .Ok(value) => http.Response.json(200, value),
    .Err(error) => http.Response.json(status(error), error),
  }
}

export fn read<Q extends Json, A extends Json, E extends Json>(
  to: Endpoint<Q, A, E>,
  response: http.Response,
): Result<A, CallError<E>> {
  if (response.status == 200) {
    return response.json<A>().mapErr((e) => .Protocol(200, `${e.message} at ${e.path}`))
  }
  return match (response.json<E>()) {
    .Ok(error) => .Err(.Refused(error)),
    .Err(_) => .Err(.Protocol(response.status, "not a refusal of this endpoint")),
  }
}
```

`deals.cn` is the whole contract. The page and the server import it:

<!-- sample: today file deals.cn -->
```canoa
import { Endpoint } from "./endpoint"

export type Deal = {
  key: string,
  revision: int,
  title: string,
  cents: int,
  stage: int = 0,
  note?: string,
}

export enum Ask { List, Save(deal: Deal) }

export enum Refusal { Malformed(at: string, problem: string), Stale }

export const deals: Endpoint<Ask, Deal[], Refusal> = { path: "/api/deals" }
```

`main.cn` holds a server in memory and a client that calls it with no network, so the program runs on each target:

<!-- sample: today run -->
```canoa
import * as http from "std:http"
import { Ask, Deal, Refusal, deals } from "./deals"
import { CallError, answer, ask, read } from "./endpoint"

let rows: Deal[] = [{ key: "k1", revision: 1, title: "Site", cents: 120000 }]

async fn change(question: Ask): Result<Deal[], Refusal> {
  match (question) {
    .List => {
      return .Ok(rows)
    }
    .Save(deal) => {
      const at =
        rows.findIndex((row) => row.key == deal.key && row.revision == deal.revision) ??
          return .Err(.Stale)
      rows[at] = { ...deal, revision: deal.revision + 1 }
      return .Ok([rows[at]])
    }
  }
}

fn status(refusal: Refusal): int {
  return match (refusal) {
    .Malformed(_, _) => 400,
    .Stale => 409,
  }
}

async fn handle(request: http.Request): http.Response {
  return await answer(deals, request, change, (e) => .Malformed(e.path, e.message), status)
}

async fn call(question: Ask): Result<Deal[], CallError<Refusal>> {
  return read(deals, await handle(ask(deals, question)))
}

export async fn main() {
  print(await call(.Save({ key: "k1", revision: 1, title: "Loja", cents: 5000 })))
  print(await call(.Save({ key: "k1", revision: 1, title: "Late", cents: 1 })))
  const body = `{"kind":"Save","deal":{"key":"k1","title":"X","cents":1}}`.bytes()
  const reply = await handle({ ...ask(deals, .List), body: body })
  print(`${reply.status} ${reply.text() ?? ""}`)
  print(read(deals, http.Response.text(502, "<html>")))
}
```

```text
Ok([{ key: "k1", revision: 2, title: "Loja", cents: 5000, stage: 0, note: null }])
Err(Refused(Stale))
400 {"kind":"Malformed","at":"$.deal.revision","problem":"missing field"}
Err(Protocol(502, "not a refusal of this endpoint"))
```

The output is the same on TypeScript, Rust, Swift and Kotlin. In a real program the client passes the fields of `ask(...)` to `http.fetch`, and the server passes `handle` to `http.serve`. In 0.1 that is a TypeScript client and a Rust server (STD4), the split of the CRM. On Swift and Kotlin a host sends the request, as `examples/hosts` does.
The generated code is ordinary too: a record, an enum, and generic functions with the codecs of their types (TYP13).

### 2.2 What the types catch

| Mistake | CRM today | Typed endpoint |
| --- | --- | --- |
| A misspelled operation | status 405 at run time | CN2011, "`Ask` has no variant ..." |
| A new operation that the server does not handle | the arm `_` reads all deals | the `match` in `change` is not complete |
| A missing field in the body | 422 with no place | 400 with `$.deal.revision` |
| An answer of another shape | "Resposta inválida." | `Protocol(200, "... at $.x")` |
| A new kind of refusal that the page does not show | the text appears as it is | the `match` in the page is not complete |

**Invalid example.** A server that forgets an operation:

<!-- sample: today error CN2407 -->
```canoa
enum Ask { List, Save(title: string), Remove(key: string) }

fn change(question: Ask): string {
  return match (question) {
    .List => "list",
    .Save(title) => title,
  }
}
```

```text
error[CN2407]: This match does not handle .Remove.
```

The diagnostic exists in 0.1, so the contract needs no new declaration.

## 3. Errors

Three kinds of failure stay apart, because the page reacts differently to each:

| Kind | Who makes it | Form on the wire | In the client |
| --- | --- | --- | --- |
| Malformed: the body is not a question | `answer`, before the handler runs | status 400, `Malformed(at, problem)` | `Refused(.Malformed(...))`: a bug or an old page |
| A refusal of the application | the handler | the status that `status(refusal)` gives, and the refusal as JSON | `Refused(error)`: show it, or load again after `Stale` |
| Protocol: the answer is not from this endpoint | a proxy, a login page, a newer server | any status and any body | `Protocol(status, problem)`: "try again later" |

No connection at all stays an `HttpError` of `http.fetch`. The malformed request of section 2.1 is `{"kind":"Save","deal":{"key":"k1","title":"X","cents":1}}`. The four targets give the same path and the same text, because STD3 (rule 8) fixes which error comes first. The helper passes `at` and `problem` to the client. They name a field and never its value, so no content of a deal goes into a log.

**The guards stay outside.** The CRM also checks the host name and the header `x-crm`. That is a rule about who may ask, not about the shape of a question. The helper must not hide it, so the server calls it before `answer`.

**The method.** Each question is a `POST` with one path. It loses the HTTP cache for reads, and an access log shows only the path. The CRM sends `cache-control: no-store`, so it loses nothing. An API that needs a cached `GET` keeps its own route.

## 4. Wire compatibility and evolution

The wire is the format of STD3. The proposal adds no rule to it. It writes down what a team may change.

### 4.1 The table

"Old" and "new" are builds of the client and the server with different contracts.

| Change | New reads old | Old reads new | Verdict |
| --- | --- | --- | --- |
| Add an optional field, or one with a default | `null` or the default | ignores it | safe to read; see 4.2 for a write |
| Add a required field | `Err`, `missing field` | ignores it | server last: make it optional first |
| Remove an optional field | ignores it | `null` | safe |
| Remove a required field | ignores it | `Err` | client first |
| Rename a field | as remove and add | | never; add the new one, then remove the old one |
| Add a variant to a question | works | the old server answers 400 | server first |
| Add a variant to a refusal | works | the client gets `Protocol(status, ...)` | safe to read, and the status survives |
| Give an enum its **first** variant with a payload | `Err` for every variant | `Err` for every variant | never |
| `int` to `float` | works | `Err` for `1.5` | server last |

The last row is a trap of the format. An enum with no payload is written as its name, `"Stale"`. With one payload in the type, the same variant is written `{"kind":"Stale"}` (STD3). A run on four targets showed that neither side reads the other. So a refusal or a question that crosses the wire starts with at least one payload.

### 4.2 A scenario

A shop adds a currency to its deals. The page that a user opened yesterday has the old contract.

<!-- sample: today run -->
```canoa
import * as json from "std:json"

type DealV1 = { key: string, title: string }
type DealV2 = { key: string, title: string, currency: string = "BRL" }

enum RefusalV1 { Stale, Invalid(at: string) }
enum RefusalV2 { Stale, Invalid(at: string), Locked(by: string) }

export fn main() {
  const stored: DealV2 = { key: "k1", title: "Site", currency: "EUR" }
  print(json.decode<DealV2>(`{"key":"k1","title":"Site"}`))
  print(json.decode<DealV1>(json.encode(stored)))
  const locked: RefusalV2 = .Locked("ana")
  print(json.decode<RefusalV1>(json.encode(locked)))
  match (json.decode<DealV1>(json.encode(stored))) {
    .Ok(seen) => print(json.decode<DealV2>(json.encode({ ...seen, title: "Loja" }))),
    .Err(error) => print(error.message),
  }
}
```

```text
Ok({ key: "k1", title: "Site", currency: "BRL" })
Ok({ key: "k1", title: "Site" })
Err({ message: "unknown variant \"Locked\"", path: "$.kind" })
Ok({ key: "k1", title: "Loja", currency: "BRL" })
```

Lines 1 and 2 show that both builds read each other. **Line 4 is a loss of data.** The old page changed the title, sent the whole deal, and a deal in `EUR` is now in `BRL`. Nothing failed. The rule for a contract follows:

> A question that changes a record names the change, not the whole record: `Rename(key, revision, title)`, not `Save(deal)`.

`examples/shared` already does this with its enum `Change`. If a program must send whole records, the server refuses a contract that is older than the record: a required field `schema: int` in the question, and a refusal `Outdated`.

### 4.3 How a team notices

`canoa sync` records the API of a package for each native target (MOD2). It does not record a wire format. The proposal is a test and not a tool: the contract module holds one JSON text for each variant that was ever released, and a `test` block decodes each of them. This is the method of `contract.txt` (TEST5).

## 5. The binary codec experiment

**The question.** Does a binary form make a real call faster or smaller than JSON after compression? Nobody has measured it, so there is no claim here.

**The form.** The encoder writes the values of a record in the order of the fields, with no names. An `int` is a variable-length number, a string is its length and its UTF-8 bytes, a variant is its index. The first 8 bytes are a hash of the type. A reader with another hash refuses the message, so **there is no evolution at all**: the table of 4.1 does not hold. This limits the form to two programs that are built and released together.

**The rules.** It is a lab in `labs/`, written by hand for `Deal[]`, with no `binary.encode` in `std` and no change of the compiler. The client asks for it with an `accept` header, and the server falls back to JSON.

**What to measure,** on the machines of [testing §12.4](../toolchain/testing.md), with 1, 100 and 10,000 deals:

1. bytes on the wire: JSON, JSON with gzip, binary, binary with gzip;
2. time to encode and decode on each target, beside the workloads `json-encode` and `json-decode` of the [benchmarks](../../benchmarks/README.md);
3. bytes of code that the reader adds to the browser bundle.

**The stop rule.** The experiment ends with "no" unless the binary form with gzip is at most half the size of JSON with gzip, or decoding in the browser is at least twice as fast at 100 deals. JavaScript has a native JSON reader and no native reader of this form, so the second goal is not expected on TypeScript.

## 6. Nuclo

The page of the CRM is one module, `client.cn`, with 472 lines. What a Nuclo developer writes only because the language is Canoa:

| Glue in `client.cn` | Count | Cause | Answer |
| --- | --- | --- | --- |
| `extern type View`, `extern type Label` | 2 | no foreign type in a signature | B-01, proposal A |
| `extern fn named(text)` and its calls | 1 and 5 lines | a key such as `"aria-label"` is CN1134 | the change below |
| `const text: string = e.currentTarget.value` | 6 lines read `currentTarget` | a foreign value gets its type where it enters (FFI5a) | a helper in the page; it exists for the text inputs (`field`) |
| `(text) => { draft.x = text }` | 8 | a lambda sets one field | none, see 7 |
| `refresh()` | 6 lines | Nuclo redraws when it is told | none; `act` already wraps the events |

### 6.1 A quoted key for foreign objects

<!-- sample: today error CN1134 -->
```canoa
import { document } from "ts:global"

export fn main() {
  document.body.append({ "aria-label": "Close" }) // error: quoted-field
}
```

Every web library needs such keys: `aria-label`, `data-id`, `Content-Type`. The way out today is raw text for each one.

**Proposed.** The literal above is legal where its value goes to foreign TypeScript code and has no Canoa type (FFI5a). The key is printed as it is written. Everywhere else CN1134 stays, because a record has fields and not strings, and Rust, Swift and Kotlin have no name for such a field. With a Canoa type expected, the message must say why:

<!-- sample: proposed -->
```canoa-proposed
type Options = { label: string }

const options: Options = { "aria-label": "Close" }
```

```text
error[CN1134]: A field name is a name, not a string. `Options` has no such field;
  a quoted key is legal only in an object for a TypeScript library.
```

On Rust, Swift and Kotlin nothing is printed, because the code is inside `#if (ts)`.

## 7. Library or language

| Need | Library helper today | Language change |
| --- | --- | --- |
| One contract for client and server | yes: section 2 | none |
| Path of a wrong field | yes | none |
| Sending with a timeout, one place for headers | yes: a function `call` over `http.fetch` | none |
| A test client | yes: `handle(ask(...))`, as in section 2.1 | none |
| A foreign type in a signature | no | B-01, A |
| A quoted key | raw text for each key | section 6.1 |
| Wire form of `Result<void, E>` | an empty record as the answer | already [next] in STD3 |

### 7.1 Alternatives

| Alternative | Why not |
| --- | --- |
| A declaration `endpoint deals(Ask): Deal[] or Refusal` in the language | It adds a word for what an enum and a generic function already do (G4). It would fix one style of HTTP in the grammar. |
| A generator that reads the server and writes a client | The client and the server are one source already. A generated file brings back the step that CRM-05 removed. |
| OpenAPI as the source | Good for foreign clients. As an output of `canoa` it is a later question; as the source it replaces the types of the language. |
| A two-way binding `input(&draft.title)` | The page would keep the place longer than the call, and an `&` argument ends with the call (VAL13, X5). |

## 8. The measurement plan

No number here is a result. The plan measures one pinned revision of the CRM before and after a port to section 2. The size of `dist/browser.js` in the working folder is from an older build, so it is not quoted.

**Boilerplate.** Count the lines that `canoa fmt` prints, without empty lines and comments, in three groups:

1. **contract:** operation names, dispatch, body and answer codecs, status codes. Today: `client.cn` 83–122, `server.cn` 16–38, `store.cn` 7 and 20–35, and the three codec wrappers of `model.cn`;
2. **test contract:** the client of `tests/http.ts` and the answers of `tests/ui.test.ts`;
3. **Nuclo glue:** the rows of the table of section 6.

The helper counts once, in its own row. A port that only moves lines into the helper has not won.

**Bundle.** In a fresh checkout with the lockfile: `canoa build --target ts --release`, then the bundler step of the CRM. Record raw, minified and gzip bytes of the page, before and after, three times. The helper is generic, so its cost is the codecs of `Ask` and `Refusal`. The same for the Rust program: size of the release binary.

**Defects.** Make the five mistakes of section 2.2 on purpose in both versions. Record who finds each: `canoa check`, a test, or nobody.

## 9. Tests on four targets

| Case | Expected on TypeScript, Rust, Swift and Kotlin |
| --- | --- |
| `run`: section 2.1 | its four lines |
| `run`: section 4.2, and the first payload of an enum in both directions | its four lines; `Err` at `$`, twice |
| `run`: a question that is not JSON, is empty, or is not UTF-8 | 400 with `invalid JSON` or `invalid UTF-8` at `$` |
| `run`: an answer of 200 with a wrong type at index 1 | `Protocol(200, "... at $[1].cents")` |
| `check`: the invalid example of 2.2 | the error at the `match` |
| `check`: section 6.1, both samples | no error; CN1134 |
| live: a TypeScript client against the Rust server of the CRM, with a disposable store | the texts of `run` 1 and 3 |

## 10. Graduation criteria

- **The helper** goes into a package when two programs use it unchanged, the contract group of section 8 shrinks by at least a third in the CRM, and the page grows by at most 1 kB after gzip. Both limits are proposed, not measured.
- **The binary codec** follows its stop rule. **The quoted key** goes into the plan with B-01, A. It is done when `client.cn` has no `extern` line that exists only for a key, and the four-target cases of section 9 pass.

## 11. Cost and risk

- The helper costs no compiler work. Its risk is taste: a package with an HTTP style becomes a framework. So it stays below 100 lines and has no router.
- The quoted key touches the parser, the foreign literal of step 3 and the TypeScript printer.
- The rules of section 4 are conventions. The compiler cannot see that `Save(deal)` loses a field.

## 12. Open questions for the owner

1. Where does the helper live first: in the CRM, in `examples/shared`, or in a package `@canoa/endpoint`?
2. Does a malformed request answer 400, as here and in `examples/shared`, or 422, as the CRM does now?
3. Is the quoted key worth a rule that holds only for foreign objects, or must records accept it too, with an escaped name on each target?
4. Is a contract test (4.3) enough, or should `canoa sync` record the wire form of `Json` types that are `public`?
