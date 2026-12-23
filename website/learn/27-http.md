# 27. HTTP

A web service is a function from a request to a response. Canoa takes this literally: the
handler is a normal `async fn` that you can call in a test, on every target. `std:http` adds
the two parts that touch the network, a client and a server.

In 0.1 each of the two parts exists on one target. This chapter shows how to write the rest
of the program so that it does not care.

## Contents

- [What exists where](#what-exists-where)
- [Responses](#responses)
- [Headers](#headers)
- [A handler is a function](#a-handler-is-a-function)
- [Routes with match](#routes-with-match)
- [Parts of a path](#parts-of-a-path)
- [The query](#the-query)
- [JSON in and out](#json-in-and-out)
- [State](#state)
- [Test a handler](#test-a-handler)
- [Wrap a handler](#wrap-a-handler)
- [A service: the shared model](#a-service-the-shared-model)
- [Serve it from Rust](#serve-it-from-rust)
- [Call it from TypeScript and Kotlin](#call-it-from-typescript-and-kotlin)
- [Run both sides](#run-both-sides)
- [When a handler traps](#when-a-handler-traps)
- [What fetch can answer](#what-fetch-can-answer)
- [Serve it from another target](#serve-it-from-another-target)
- [What is not in 0.1](#what-is-not-in-01)
- [Reference](#reference)
- [Exercises](#exercises)

## What exists where

| Part of `std:http` | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `Request`, `Response`, `Headers`, `HttpError` and the options | yes | yes | yes | yes |
| `http.fetch`, the client | yes | - | - | - |
| `http.serve`, the server | - | yes | - | - |

The compiler knows this table. A use on a target that does not have the name is an error, not
a surprise at run time. This module belongs to a project with four targets:

<!-- test: error CN4402 -->
```canoa
import * as http from "std:http"

export async fn load(url: string): string? {
  const response = await http.fetch({ url })
  return response.ok()?.text()
}
```

In a project with the one target `ts` it is correct. In a project with more targets, put the
code inside `#if (ts)` ([chapter 23](23-platform-code.md)). Everything up to
[Serve it from Rust](#serve-it-from-rust) uses only the types, so it runs everywhere.

## Responses

`http.Response` is a record with a `status`, `headers` and a `body` of `Bytes`. Three
functions make the usual ones and set the content type:

<!-- test: run -->
```canoa
import * as html from "std:html"
import * as http from "std:http"

type Note = { id: int, text: string }

fn show(response: http.Response) {
  print(`${response.status} ${response.headers.get("content-type")}`)
  print(response.text())
}

export fn main() {
  const note: Note = { id: 1, text: "rope & oil" }
  show(http.Response.text(200, "hello"))
  show(http.Response.html(200, `<p>${html.escape(note.text)}</p>`))
  show(http.Response.json(201, note))
}
```

```text
200 text/plain; charset=utf-8
hello
200 text/html; charset=utf-8
<p>rope &amp; oil</p>
201 application/json
{"id":1,"text":"rope & oil"}
```

- The status is an `int`. There is no list of names; write `404`.
- `response.text()` gives a `string?`: `null` when the body is not UTF-8.
- `Response.html` does not escape anything. `html.escape` does
  ([chapter 17](17-standard-library.md#html)).

`text` and `json` are used in two ways. `http.Response.json(200, note)` makes a response, and
`response.json<Note>()` reads one. The type before the dot, or a value before the dot, tells
them apart.

For every other content type, write the record:

<!-- test: run -->
```canoa
import * as http from "std:http"

fn csv(rows: string[][]): http.Response {
  const text = rows.map((cells) => cells.join(",") + "\n").join("")
  return {
    status: 200,
    headers: http.Headers([
      ["content-type", "text/csv; charset=utf-8"],
      ["content-disposition", "attachment; filename=\"notes.csv\""],
    ]),
    body: text.bytes(),
  }
}

fn redirect(to: string): http.Response {
  return { status: 303, headers: http.Headers([["location", to]]), body: "".bytes() }
}

export fn main() {
  const response = csv([["id", "text"], ["1", "rope"]])
  print(response.headers)
  print(response.body.length)
  print(redirect("/notes").headers.get("Location"))
}
```

```text
Headers { "content-type": "text/csv; charset=utf-8", "content-disposition": "attachment; filename=\"notes.csv\"" }
15
/notes
```

## Headers

The name of a header has no case, so `Accept` and `accept` are one header. `Headers` keeps
one value for each name:

<!-- test: run -->
```canoa
import * as http from "std:http"

export fn main() {
  let headers = http.Headers([["Accept", "text/html"], ["X-Trace", "a1"]])
  headers.set("accept", "application/json")
  headers.set("cache-control", "no-store")
  print(headers.get("ACCEPT"))
  print(headers.get("cookie"))
  for (const [name, value] of headers.entries()) {
    print(`${name}: ${value}`)
  }
  print(headers == http.Headers(headers.entries().toReversed()))
}
```

```text
application/json
null
Accept: application/json
X-Trace: a1
cache-control: no-store
true
```

- `set` on a name that is there keeps the place and the first spelling.
- Two `Headers` are equal when the names and the values are; the order does not count.
- `Headers` is a value like a record. `const` makes it read-only, and a copy is independent.
- There is no `delete` and no `has` in 0.1. `headers.get(name) != null` is `has`.

## A handler is a function

The type of a handler is `async (request: http.Request) => http.Response`. A `Request` is a
record too, so a program can build one:

<!-- test: run -->
```canoa
import * as http from "std:http"

async fn handle(request: http.Request): http.Response {
  const name = request.path.stripPrefix("/hello/") ?? "stranger"
  return http.Response.text(200, `${request.method}: Hello, ${name}!`)
}

export async fn main() {
  const response = await handle({
    method: "GET",
    path: "/hello/ana",
    query: "",
    headers: http.Headers(),
    body: "".bytes(),
  })
  print(`${response.status} ${response.text()}`)
}
```

```text
200 GET: Hello, ana!
```

| Field of `Request` | Holds |
| --- | --- |
| `method` | `"GET"`, `"POST"`, ... as it was sent |
| `path` | the part before `?`, not decoded: `/a%20b` stays as it is |
| `query` | the part after `?`, not decoded, or `""` |
| `headers` | the headers with their names in lower case |
| `body` | all bytes of the body |

A handler that waits for nothing is still an `async fn`, because `serve` asks for that type.

## Routes with match

A router needs no library. Put the method and the path in a tuple and `match` on it:

<!-- test: run -->
```canoa
import * as http from "std:http"

fn route(method: string, path: string): http.Response {
  return match ([method, path]) {
    ["GET", "/"] => http.Response.html(200, "<h1>Notes</h1>"),
    ["GET", "/health"] => http.Response.text(200, "ok"),
    ["GET", _] => http.Response.text(404, "not found"),
    _ => http.Response.text(405, "only GET is allowed"),
  }
}

export fn main() {
  const requests: [string, string][] = [["GET", "/"], ["GET", "/nothing"], ["PUT", "/"]]
  for (const [method, path] of requests) {
    print(`${method} ${path} -> ${route(method, path).status}`)
  }
}
```

```text
GET / -> 200
GET /nothing -> 404
PUT / -> 405
```

The arms are tried from top to bottom, so the order is the priority. The compiler asks for the
last arm: a request that nobody thought of gets an answer.

## Parts of a path

For `/notes/7`, read the path into an enum first. The parsing is then in one place, and the
`match` over the enum has the check of [chapter 8](08-enums-and-match.md#every-case-checked):
add a route, and the compiler shows where its answer is missing.

<!-- test: run -->
```canoa
import * as http from "std:http"

enum Route { Home, Notes, Note(id: int), Unknown }

fn routeOf(path: string): Route {
  if (path == "/") {
    return .Home
  }
  const parts = path.split("/").slice(1)
  if (parts[0] != "notes") {
    return .Unknown
  }
  if (parts.length == 1) {
    return .Notes
  }
  const id = int.parse(parts[1]) ?? return .Unknown
  return parts.length == 2 ? .Note(id) : .Unknown
}

fn answer(method: string, path: string): http.Response {
  return match ([method, routeOf(path)]) {
    ["GET", .Home] => http.Response.text(200, "welcome"),
    ["GET", .Notes] => http.Response.text(200, "all notes"),
    ["GET", .Note(id)] => http.Response.text(200, `note ${id}`),
    ["DELETE", .Note(id)] => http.Response.text(200, `deleted ${id}`),
    [_, .Unknown] => http.Response.text(404, "not found"),
    _ => http.Response.text(405, "method not allowed"),
  }
}

export fn main() {
  const requests: [string, string][] = [
    ["GET", "/notes"],
    ["GET", "/notes/7"],
    ["DELETE", "/notes/7"],
    ["GET", "/notes/x"],
    ["GET", "/notes/7/more"],
    ["PATCH", "/notes"],
  ]
  for (const [method, path] of requests) {
    const response = answer(method, path)
    print(`${method} ${path} -> ${response.status} ${response.text()}`)
  }
}
```

```text
GET /notes -> 200 all notes
GET /notes/7 -> 200 note 7
DELETE /notes/7 -> 200 deleted 7
GET /notes/x -> 404 not found
GET /notes/7/more -> 404 not found
PATCH /notes -> 405 method not allowed
```

## The query

`request.query` is the raw text `q=rope+%26+oil&max=5`. Canoa 0.1 has no function that reads
it. These three functions do, with the rules of a browser form:

<!-- test: run -->
```canoa
fn hex(c: char): int? {
  return "0123456789abcdef".indexOf(string(c).toLowerCase())
}

// "a%20b+c" is "a b c". A broken escape, or bytes that are not UTF-8, give null.
fn decodePart(text: string): string? {
  let bytes: u8[] = []
  const chars = text.replaceAll("+", " ").chars()
  let i = 0
  while (i < chars.length) {
    if (chars[i] == '%') {
      const high = hex(chars.at(i + 1) ?? return null) ?? return null
      const low = hex(chars.at(i + 2) ?? return null) ?? return null
      bytes.push(u8(high * 16 + low))
      i += 3
    } else {
      bytes.push(...string(chars[i]).bytes().toArray())
      i += 1
    }
  }
  return string.fromUtf8(Bytes.from(bytes))
}

fn parseQuery(query: string): Map<string, string> {
  let values = Map<string, string>()
  for (const pair of query.split("&")) {
    const name = decodePart(pair.before("=") ?? pair) ?? continue
    const value = decodePart(pair.after("=") ?? "") ?? continue
    if (!name.isEmpty) {
      values.set(name, value)
    }
  }
  return values
}

export fn main() {
  const query = parseQuery("q=rope+%26+oil&max=5&place=caf%C3%A9&broken=%zz&open")
  print(query)
  const max = int.parse(query.get("max") ?? "") ?? 20
  print(max + 1)
}
```

```text
Map { "q": "rope & oil", "max": "5", "place": "café", "open": "" }
6
```

The pair with the broken escape is left out. A name that occurs twice keeps its last value. When
a form sends a list, use a `Map<string, string[]>`.

## JSON in and out

`request.json<T>()` reads the body as a `T` and gives a `Result`. A wrong body is a normal
answer for the client, with the status 400 and the reason:

<!-- test: run -->
```canoa
import * as http from "std:http"

type Draft = { text: string, tags: string[] = [] }

type Problem = { error: string }

fn problem(status: int, error: string): http.Response {
  const body: Problem = { error }
  return http.Response.json(status, body)
}

async fn create(request: http.Request): http.Response {
  const draft = match (request.json<Draft>()) {
    .Ok(value) => value,
    .Err(error) => {
      return problem(400, `${error.message} at ${error.path}`)
    }
  }
  if (draft.text.trim().isEmpty) {
    return problem(422, "the text is empty")
  }
  return http.Response.json(201, draft)
}

async fn post(body: string): string {
  const headers = http.Headers([["content-type", "application/json"]])
  const request: http.Request = {
    method: "POST",
    path: "/notes",
    query: "",
    headers,
    body: body.bytes(),
  }
  const response = await create(request)
  return `${response.status} ${response.text()}`
}

export async fn main() {
  print(await post(`{"text": "buy rope", "extra": true}`))
  print(await post(`{"text": " "}`))
  print(await post(`{"text": "buy rope", "tags": ["a", 2]}`))
  print(await post(`{"title": "buy rope"}`))
  print(await post("text=rope"))
}
```

```text
201 {"text":"buy rope","tags":[]}
422 {"error":"the text is empty"}
400 {"error":"expected a string, found a number at $.tags[1]"}
400 {"error":"missing field at $.text"}
400 {"error":"invalid JSON at $"}
```

The type is the check of the shape: which fields, which types, which defaults. What a type
cannot say, such as "not empty", is code after it. [Chapter 16](16-json.md) has the rules of
the decoder.

## State

State that lives as long as the service is a top-level `let`. All requests share it, and no
lock is needed: between two `await`s a handler runs alone
([chapter 18](18-async.md#shared-state)).

<!-- test: run -->
```canoa
import * as http from "std:http"

type Counter = { visits: Map<string, int> }

let counter: Counter = { visits: Map() }

async fn handle(request: http.Request): http.Response {
  const visits = (counter.visits.get(request.path) ?? 0) + 1
  counter.visits.set(request.path, visits)
  return http.Response.text(200, `visit ${visits} of ${request.path}`)
}

export async fn main() {
  for (const path of ["/a", "/b", "/a"]) {
    const request: http.Request = {
      method: "GET",
      path,
      query: "",
      headers: http.Headers(),
      body: "".bytes(),
    }
    print((await handle(request)).text())
  }
}
```

```text
visit 1 of /a
visit 1 of /b
visit 2 of /a
```

Read the state, decide and write it with no `await` in between. The state is in memory: it is
gone when the program ends, and two copies of the program do not share it.

## Test a handler

No server, no port and no mock: a test calls the handler. A small function `ask` builds the
request.

<!-- test: test -->
```canoa
import * as http from "std:http"

type Note = { id: int, text: string }

let notes: Note[] = []

fn find(path: string): Note? {
  const id = int.parse(path.stripPrefix("/notes/") ?? return null)
  return notes.find((note) => note.id == id)
}

export async fn handle(request: http.Request): http.Response {
  if (request.method == "POST" && request.path == "/notes") {
    const note: Note = { id: notes.length + 1, text: request.text() ?? "" }
    notes.push(note)
    return http.Response.json(201, note)
  }
  const note = find(request.path)
  return note == null ? http.Response.text(404, "no such note") : http.Response.json(200, note)
}

async fn ask(method: string, path: string, body: string = ""): [int, string] {
  const headers = http.Headers()
  const response = await handle({ method, path, query: "", headers, body: body.bytes() })
  return [response.status, response.text() ?? "not UTF-8"]
}

test "a note that was added can be read" {
  notes.clear()
  assertEqual(await ask("POST", "/notes", "rope"), [201, `{"id":1,"text":"rope"}`])
  assertEqual(await ask("GET", "/notes/1"), [200, `{"id":1,"text":"rope"}`])
}

test "an unknown note is a 404" {
  notes.clear()
  assertEqual((await ask("GET", "/notes/1"))[0], 404)
  assertEqual((await ask("GET", "/notes/x"))[0], 404)
}
```

```text
ok a note that was added can be read
ok an unknown note is a 404
```

These tests run on all targets of the project, also on one that has no server yet.

## Wrap a handler

A log, a key or a limit is a function that takes a handler and gives a handler. Other
libraries call it middleware:

<!-- test: run -->
```canoa
import * as http from "std:http"

type Handler = async (request: http.Request) => http.Response

fn logged(next: Handler): Handler {
  return async (request) => {
    const response = await next(request)
    print(`${request.method} ${request.path} -> ${response.status}`)
    return response
  }
}

fn withKey(key: string, next: Handler): Handler {
  return async (request) => {
    if (request.headers.get("authorization") != `Bearer ${key}`) {
      return http.Response.text(401, "a key is needed")
    }
    return await next(request)
  }
}

async fn hello(request: http.Request): http.Response {
  return http.Response.text(200, `hello from ${request.path}`)
}

export async fn main() {
  const app = logged(withKey("k1", hello))
  let request: http.Request = {
    method: "GET",
    path: "/",
    query: "",
    headers: http.Headers(),
    body: "".bytes(),
  }
  print((await app(request)).text())
  request.headers.set("Authorization", "Bearer k1")
  print((await app(request)).text())
}
```

```text
GET / -> 401
a key is needed
GET / -> 200
hello from /
```

Read the line from the inside out: `hello`, only with a key, and all of it logged.

## A service: the shared model

The rest of the chapter builds one project with a server on Rust and clients on TypeScript
and Kotlin. All of them use one model.

<!-- test: shell -->
```sh
mkdir -p notes/src && cd notes
```

<!-- test: write canoa.json -->
```json
{
  "name": "notes",
  "src": "src",
  "main": "main.cn",
  "targets": {
    "ts": { "platform": "node" },
    "rust": {},
    "kotlin": { "package": "dev.example.notes", "platform": "jvm" }
  }
}
```

The model holds the types and the rules that both sides need. It knows nothing about HTTP:

<!-- test: write src/model.cn -->
```canoa
export type Note = { id: int, text: string, done: bool = false }

export type Draft = { text: string }

export type Problem = { error: string }

export fn validate(draft: Draft): string? {
  if (draft.text.trim().isEmpty) {
    return "the text is empty"
  }
  return draft.text.count() > 200 ? "the text is too long" : null
}
```

A page can call `validate` before it sends the form, and the server calls it again, because a
server trusts nobody. The rule exists once.

<!-- test: write src/api.cn -->
```canoa
import * as http from "std:http"
import { Draft, Note, Problem, validate } from "./model"

let notes: Note[] = []

fn problem(status: int, error: string): http.Response {
  const body: Problem = { error }
  return http.Response.json(status, body)
}

fn create(request: http.Request): http.Response {
  const draft = match (request.json<Draft>()) {
    .Ok(value) => value,
    .Err(error) => {
      return problem(400, `${error.message} at ${error.path}`)
    }
  }
  const reason = validate(draft)
  if (reason != null) {
    return problem(422, reason)
  }
  const note: Note = { id: notes.length + 1, text: draft.text }
  notes.push(note)
  return http.Response.json(201, note)
}

export async fn handle(request: http.Request): http.Response {
  return match ([request.method, request.path]) {
    ["GET", "/notes"] => http.Response.json(200, notes),
    ["GET", "/crash"] => http.Response.json(200, notes[1000]),
    ["POST", "/notes"] => create(request),
    _ => problem(404, "not found"),
  }
}
```

`/crash` holds a bug on purpose, for [a later section](#when-a-handler-traps).

The client does not know how a request travels either. It takes a function `send`:

<!-- test: write src/client.cn -->
```canoa
import * as json from "std:json"
import { Draft, Note, Problem } from "./model"

public type Call = { method: string, path: string, body?: string }

public type Reply = { status: int, text: string }

export type Send = async (call: Call) => Result<Reply, Error>

async fn ask<T extends Json>(send: Send, call: Call): Result<T, Error> {
  const reply = try await send(call)
  if (reply.status >= 400) {
    const reason = json.decode<Problem>(reply.text).ok()?.error ?? "no reason given"
    return .Err(Error(`${reply.status}: ${reason}`))
  }
  return .Ok(try json.decode<T>(reply.text))
}

export async fn list(send: Send): Result<Note[], Error> {
  return await ask(send, { method: "GET", path: "/notes" })
}

export async fn add(send: Send, draft: Draft): Result<Note, Error> {
  return await ask(send, { method: "POST", path: "/notes", body: json.encode(draft) })
}
```

`ask` finds its `T` from the result type of the function around it. `Call` and `Reply` are
`public`, because native code will use them below.

Now the client and the server can meet in a test, with no network between them:

<!-- test: write src/contract.cn -->
```canoa
import * as http from "std:http"
import { handle } from "./api"
import { Call, Reply, Send, add, list } from "./client"

async fn inMemory(call: Call): Result<Reply, Error> {
  const { method, path } = call
  const body = (call.body ?? "").bytes()
  const response = await handle({ method, path, query: "", headers: http.Headers(), body })
  return .Ok({ status: response.status, text: response.text() ?? "" })
}

test "the client understands the server" {
  const send: Send = inMemory
  const note = (await add(send, { text: "rope" })).ok()
  assertEqual(note?.id, 1)
  assertEqual((await list(send)).ok()?.length, 1)
  const refused = (await add(send, { text: "" })).err()?.message ?? "it was accepted"
  assertEqual(refused, "422: the text is empty")
}
```

Change a field of `Note`, and both sides change with it. Change only one side, and this test
or the compiler says so. It runs [below](#run-both-sides), when the project is complete.

## Serve it from Rust

`http.serve(options, handler)` listens on a port and calls the handler for each request. It
runs in the Canoa runtime for Rust, on hyper and tokio.

<!-- test: write src/main.cn -->
```canoa
import * as env from "std:env"
import * as http from "std:http"
import * as process from "std:process"
import * as time from "std:time"
import { handle } from "./api"
import { Send, add, list } from "./client"
import { send } from "./network"

#if (rust) {
  async fn stopAfter(ms: int) {
    await time.sleep(ms)
    process.exit(0)
  }

  async fn app(request: http.Request): http.Response {
    if (request.method == "POST" && request.path == "/stop") {
      spawn stopAfter(50)
      return http.Response.text(200, "bye")
    }
    return await handle(request)
  }

  async fn serve(port: int): int {
    print("the server starts")
    spawn stopAfter(120000)
    match (await http.serve({ port, host: "127.0.0.1" }, app)) {
      .Ok(_) => {
        return 0
      }
      .Err(error) => {
        print(`cannot listen: ${error.kind}`)
        return 1
      }
    }
  }
}

#if (!rust) {
  async fn show(base: string): int {
    const server: Send = async (call) => await send(base, call)
    print(await add(server, { text: "buy rope" }))
    print(await add(server, { text: " " }))
    print((await list(server)).ok()?.map((note) => note.text))
    return 0
  }
}

export async fn main(): int {
  const port = int.parse(env.get("PORT") ?? "8080") ?? 8080
  #if (rust) {
    return await serve(port)
  } #else {
    return await show(`http://127.0.0.1:${port}`)
  }
}
```

- **`port`** is a number from 0 to 65535; any other number is a trap. The port 0 lets the
  system choose, but in 0.1 the program cannot ask which one it got, so give a real one.
- **`host`** is `"0.0.0.0"` when you leave it out: every network interface. During
  development write `"127.0.0.1"`, and nobody else in the network reaches the service.
- **Limits.** A body above 2 MiB gets the status 413 and does not reach the handler. The option
  `maxBodyBytes` changes that limit. A client that is silent for 30 seconds loses its connection.
- **The result** is a `Result<void, HttpError>`. `serve` returns only when it cannot listen,
  because the port is taken for example. Otherwise it runs until the program ends.
- **To stop**, call `process.exit`. The function `stopAfter` waits 50 milliseconds first, so
  that the answer to `/stop` still leaves. A real service has no such route; the system stops
  it. The second use, after two minutes, is there for this page: its test must end.

## Call it from TypeScript and Kotlin

The module `network.cn` has one `send` for each target that has a client. On TypeScript it is
`http.fetch`. On Kotlin it is an `extern async fn` with a few lines of Kotlin
([chapter 24](24-calling-native-code.md)):

<!-- test: write src/network.cn -->
````canoa
import * as http from "std:http"
import { Call, Reply } from "./client"

#if (ts) {
  export async fn send(base: string, call: Call): Result<Reply, Error> {
    const { method, path, body } = call
    const url = base + path
    const response = try await http.fetch({ url, method, body: body?.bytes(), timeoutMs: 5000 })
    return .Ok({ status: response.status, text: response.text() ?? "" })
  }
}

#if (kotlin) {
  import { URI } from "kotlin:java.net"
  import { HttpClient, HttpRequest, HttpResponse } from "kotlin:java.net.http"

  kotlin```
  private fun exchange(base: String, call: Call): Reply {
      val body = call.body?.let { HttpRequest.BodyPublishers.ofString(it) }
          ?: HttpRequest.BodyPublishers.noBody()
      val request = HttpRequest.newBuilder(URI.create(base + call.path)).method(call.method, body).build()
      val response = HttpClient.newHttpClient().send(request, HttpResponse.BodyHandlers.ofString())
      return Reply(response.statusCode().toLong(), response.body())
  }
  ```

  export extern async fn send(base: string, call: Call): Result<Reply, Error> {
    kotlin`exchange(base, call)`
  }
}
````

- Both functions have the same signature, so the rest of the program sees one `send`.
- The types of `std:http` do not cross into native code in 0.1. That is why `Call` and `Reply`
  are types of the project.
- With the result `Result<T, Error>`, an exception of Kotlin becomes an `.Err`. With another
  result type it would be a trap.
- The Kotlin lines block the thread while they wait. That is fine for a command line program
  with one request. `sendAsync` with `await` of `kotlinx-coroutines` does not block.
- Swift works in the same way, with `URLSession`. The project `examples/swift` of the
  repository has [its host file](../../examples/swift/Sources/AppCore/Network.swift).

## Run both sides

First the test of the contract, which needs no server:

<!-- test: shell -->
```sh
canoa fmt --check 2> /dev/null
canoa test --target ts 2> /dev/null
```

<!-- test: stdout -->
```text
ok the client understands the server
```

Now the real thing. Node finds a free port, the server starts in the background, and the two
clients call it:

<!-- test: shell -->
```sh
cat > port.mjs <<'END'
import { createServer } from "node:net";
const server = createServer().listen(0, "127.0.0.1", () => {
  console.log(server.address().port);
  server.close();
});
END
export PORT=$(node port.mjs)
echo "http://127.0.0.1:$PORT" > url.txt
canoa run --target rust > server.log 2> server.err &
curl --silent --retry 120 --retry-delay 1 --retry-connrefused "$(cat url.txt)/notes"
echo
canoa run --target ts
canoa run --target kotlin
```

<!-- test: stdout -->
```text
[]
Ok({ id: 1, text: "buy rope", done: false })
Err(Error: 422: the text is empty)
["buy rope"]
Ok({ id: 2, text: "buy rope", done: false })
Err(Error: 422: the text is empty)
["buy rope", "buy rope"]
```

The first line is the answer to `curl`, which waits until the server is there. The error of
the second line in each group has the text of the server and arrived as an `Error`.

## When a handler traps

A bug in one request must not stop the others. The runtime answers with the status 500 and
the text `internal error`, writes the trap line to standard error, and goes on:

<!-- test: shell -->
```sh
url=$(cat url.txt)
curl --silent --write-out ' (%{http_code})\n' "$url/crash"
curl --silent --write-out ' (%{http_code})\n' "$url/nothing"
curl --silent --write-out ' (%{http_code})\n' --request POST "$url/stop"
cat server.log
grep trap server.err
```

<!-- test: stdout -->
```text
internal error (500)
{"error":"not found"} (404)
bye (200)
the server starts
canoa: trap: index out of range
```

The client does not see the reason, because a message can tell too much. Two mistakes in a
response trap in the same way: a status outside 100 to 599, and a header with a space in its
name or a line break in its value.

What the handler changed before the trap stays changed. Check first and change after, as in
[chapter 13](13-errors.md#your-own-error-types).

## What fetch can answer

A server that says 404 or 500 did answer, so `fetch` gives `.Ok` with that status, as in
TypeScript. An `.Err` means that there is no response. Its `kind` says why:

| `kind` | Reason | `message` |
| --- | --- | --- |
| `InvalidUrl` | the URL cannot be read, is not `http` or `https`, or is relative outside a browser | `invalid URL` |
| `Timeout` | the whole response did not arrive in `timeoutMs` | `timeout` |
| `Network` | everything else: no connection, no such name, a refused header | the text of the platform |

<!-- test: shell -->
```sh
mkdir -p ../kinds/src && cd ../kinds
```

<!-- test: write canoa.json -->
```json
{ "name": "kinds", "src": "src", "main": "main.cn", "targets": { "ts": { "platform": "node" } } }
```

<!-- test: write src/main.cn -->
```canoa
import * as http from "std:http"

async fn explain(options: http.FetchOptions): string {
  return match (await http.fetch(options)) {
    .Ok(response) if (response.status == 200) => response.text() ?? "not a text",
    .Ok(response) => `the server said ${response.status}`,
    .Err(error) =>
      match (error.kind) {
        .InvalidUrl => `"${options.url}" is not an address`,
        .Timeout => "too slow, try again",
        .Network => "no connection",
      },
  }
}

export async fn main() {
  print(await explain({ url: "/notes" }))
  print(await explain({ url: "http://127.0.0.1:1/notes", timeoutMs: 0 }))
  print(await explain({ url: "http://127.0.0.1:1/notes" }))
}
```

<!-- test: shell -->
```sh
canoa run
```

<!-- test: stdout -->
```text
"/notes" is not an address
too slow, try again
no connection
```

- Without `timeoutMs` there is no limit. Give one to each call that a person waits for.
- In a browser a relative URL such as `/notes` belongs to the page.
- `fetch` follows redirects. It keeps no cookies outside a browser.
- For a second try, use `retry` of [chapter 18](18-async.md#retry-with-a-pause). Repeat only
  requests that may run twice: a `GET`, not an order.

## Serve it from another target

`http.serve` is in Rust only, but the handler is not. On Node, a few lines of TypeScript take
its place. `Request` and `Response` do not cross into native code in 0.1, so a small `public`
function translates:

<!-- test: shell -->
```sh
cd ../notes
```

<!-- test: write src/host.cn -->
```canoa
import * as http from "std:http"
import { handle } from "./api"

public type HostRequest = {
  method: string,
  path: string,
  query: string,
  headers: [string, string][],
  body: Bytes,
}

public type HostResponse = { status: int, headers: [string, string][], body: Bytes }

public async fn serveOne(request: HostRequest): HostResponse {
  const { method, path, query, body } = request
  const headers = http.Headers(request.headers)
  const response = await handle({ method, path, query, headers, body })
  return { status: response.status, headers: response.headers.entries(), body: response.body }
}
```

<!-- test: write server.mjs -->
```ts
import { createServer } from "node:http";
import { buffer } from "node:stream/consumers";
import { serveOne } from "./src/host.cn.ts";

const server = createServer(async (request, reply) => {
  const [path, query = ""] = request.url.split("?");
  const headers = Object.entries(request.headers).map(([name, value]) => [name, String(value)]);
  const body = await buffer(request);
  const response = await serveOne({ method: request.method, path, query, headers, body });
  reply.writeHead(response.status, response.headers).end(response.body);
});

// Listens on a free port, calls itself once and stops.
server.listen(0, "127.0.0.1", async () => {
  const url = `http://127.0.0.1:${server.address().port}/notes`;
  const added = await fetch(url, { method: "POST", body: '{"text":"from Node"}' });
  console.log(added.status, await added.text());
  server.close();
});
```

<!-- test: shell -->
```sh
canoa build --target ts 2>/dev/null
node server.mjs
```

<!-- test: stdout -->
```text
201 {"id":1,"text":"from Node","done":false}
```

The same `serveOne` works for a Swift or a Kotlin server.
[Chapter 26](26-canoa-in-native-apps.md) shows how each project calls Canoa.

One difference: a trap in the handler is here a rejected promise in your TypeScript code.
Catch it and answer with 500, as the Rust runtime does.

## What is not in 0.1

- `fetch` on Rust, Swift and Kotlin, and `serve` on TypeScript, Swift and Kotlin. Both are
  planned for a later version.
- TLS, HTTP/2 and WebSocket. In front of a public service stands a proxy that ends TLS.
- Streaming. A body is always whole in memory, so limit the size in the proxy.
- A header that occurs twice. Two `Set-Cookie` lines in one response are not possible.
- A way to stop a server or a request from inside the program, other than `process.exit` and
  `timeoutMs`.

## Reference

| Form | Meaning |
| --- | --- |
| `import * as http from "std:http"` | the module |
| `http.Request` | `{ method, path, query, headers, body }` |
| `http.Response` | `{ status, headers, body }` |
| `http.Response.text(200, text)`, `.html(200, text)`, `.json(200, value)` | a response with its content type |
| `x.text()` | the body as a `string?` |
| `x.json<T>()` | the body as a `Result<T, json.JsonError>` |
| `http.Headers()`, `http.Headers([["name", "value"]])` | headers |
| `h.get(name)`, `h.set(name, value)`, `h.entries()` | read, change, list |
| `await http.fetch({ url, method, headers, body, timeoutMs })` | TypeScript: `Result<http.Response, http.HttpError>`; only `url` is required |
| `await http.serve({ port, host }, handler)` | Rust: `Result<void, http.HttpError>` |
| `http.HttpError` | `{ kind, message }`, with the kinds `Network`, `Timeout`, `InvalidUrl` |

## Exercises

1. Write `fn cookies(headers: http.Headers): Map<string, string>` for a header such as
   `cookie: theme=dark; lang=pt`.
2. Write a wrapper `limited(max: int, next: Handler): Handler` that answers with 413 when the
   body has more than `max` bytes.
3. Write a handler for `GET /notes?after=20` that gives 20 notes at a time, with the position
   of the next page or `null`.

<details>
<summary>Answers</summary>

<!-- test: run -->
```canoa
import * as http from "std:http"

type Handler = async (request: http.Request) => http.Response

type Page = { notes: string[], next: int? }

fn cookies(headers: http.Headers): Map<string, string> {
  let found = Map<string, string>()
  for (const part of (headers.get("cookie") ?? "").split(";")) {
    const [name, value] = part.trim().splitOnce("=") ?? continue
    found.set(name, value)
  }
  return found
}

fn limited(max: int, next: Handler): Handler {
  return async (request) => {
    if (request.body.length > max) {
      return http.Response.text(413, `at most ${max} bytes`)
    }
    return await next(request)
  }
}

const all: string[] = Array.filled(45, "").map((_, i) => `note ${i + 1}`)

async fn handle(request: http.Request): http.Response {
  const start = int.parse(request.query.after("after=") ?? "0") ?? -1
  if (start < 0) {
    return http.Response.text(400, "after is a number from 0")
  }
  const end = start + 20
  const page: Page = { notes: all.slice(start, end), next: end < all.length ? end : null }
  return http.Response.json(200, page)
}

async fn ask(query: string, body: string = ""): http.Response {
  const app = limited(10, handle)
  const headers = http.Headers()
  return await app({ method: "GET", path: "/notes", query, headers, body: body.bytes() })
}

export async fn main() {
  print(cookies(http.Headers([["Cookie", "theme=dark; lang=pt"]])))
  print((await ask("", "a long, long body")).text())
  for (const query of ["", "after=20", "after=40"]) {
    const page = (await ask(query)).json<Page>().ok() ?? continue
    print(`${page.notes.first()} to ${page.notes.last()}, next ${page.next}`)
  }
  print((await ask("after=x")).status)
}
```

```text
Map { "theme": "dark", "lang": "pt" }
at most 10 bytes
note 1 to note 20, next 20
note 21 to note 40, next 40
note 41 to note 45, next null
400
```

</details>

---

[Previous: Canoa inside a native app](26-canoa-in-native-apps.md) · [Contents](README.md) · [Next: The toolchain](28-toolchain.md)
