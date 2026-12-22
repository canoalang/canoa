# 32. Project: a web page and its service

This chapter builds a small web application: a page with canoe trips, where people sign up
for a seat. A service keeps the lists. A script in the page sends a sign-up and shows the
new list. Both are Canoa programs, and both use one package with the types, the rules and
the HTML.

The service runs on Rust and the page runs in a browser, because that is where Canoa 0.1 has
a server and a client. You need [modules](14-modules.md), [JSON](16-json.md),
[async code](18-async.md) and [HTTP](27-http.md). Chapter 27 explains requests and handlers;
this chapter only uses them.

## Contents

- [The plan](#the-plan)
- [Step 1: the shared model](#step-1-the-shared-model)
- [Step 2: one view for two programs](#step-2-one-view-for-two-programs)
- [Step 3: the service as a function](#step-3-the-service-as-a-function)
- [Step 4: serve it](#step-4-serve-it)
- [Step 5: what the page decides](#step-5-what-the-page-decides)
- [Step 6: the page itself](#step-6-the-page-itself)
- [Step 7: from Canoa to the browser](#step-7-from-canoa-to-the-browser)
- [Step 8: run both](#step-8-run-both)
- [What you built](#what-you-built)
- [Go further](#go-further)

## The plan

Three packages stand side by side, each with its own `canoa.json`:

```txt
trips/
  shared/   trip.cn     the types, the rules, the refusals
            view.cn     the trips as HTML
  server/   page.cn     the whole document
            api.cn      a request in, a response out
            main.cn     the port and the files
  page/     client.cn   what to send, what an answer means
            main.cn     the elements of the page
```

What Canoa 0.1 offers decides the shape:

| Need | In 0.1 |
| --- | --- |
| a server | `http.serve`, on Rust only |
| a client | `http.fetch`, on TypeScript only |
| HTML on the server | strings, with `html.escape` from `std:html` |
| the elements of a page | the types of TypeScript, through `ts:global` |
| a file | no module for it; a small `extern fn` reads one |
| a plugin for Vite | written, but its npm package is not published |

So the two `main.cn` files are tied to one platform, and they stay small. Everything else
takes values and returns values. It has tests, and the tests need no server and no browser.

## Step 1: the shared model

**Goal:** the types that travel between the two programs, and the rules that both must know.

<!-- test: shell -->
```sh
mkdir -p trips/shared/src trips/server/src trips/page/src && cd trips
```

<!-- test: write shared/canoa.json -->
```json
{
  "name": "shared",
  "src": "src",
  "targets": {
    "ts": { "platform": "node" },
    "rust": {},
    "swift": { "module": "Shared" },
    "kotlin": { "package": "trips.shared", "platform": "jvm" }
  }
}
```

The package has all four targets, although this project needs two. It costs nothing here,
and an app for a phone could use the package tomorrow.

The module `shared/src/trip.cn`:

<!-- test: write shared/src/trip.cn -->
```canoa
export type Trip = { id: int, title: string, seats: int, guests: string[] = [] }

export type SignUp = { name: string }

// Why a sign-up is refused. The service sends it, and the page reads it.
export enum Refusal {
  BadName(reason: string),
  NoSuchTrip,
  Full(title: string),
  AlreadyThere(name: string),
}

impl Refusal {
  fn message(self): string {
    return match (self) {
      .BadName(reason) => reason,
      .NoSuchTrip => "This trip does not exist.",
      .Full(title) => `There is no free seat on "${title}".`,
      .AlreadyThere(name) => `${name} is on the list already.`,
    }
  }
}

// The name as it goes on the list. The page asks this too, before it sends anything.
export fn checkName(text: string): Result<string, Refusal> {
  const name = text.trim()
  if (name.isEmpty) {
    return .Err(.BadName("Please write your name."))
  }
  if (name.count() > 40) {
    return .Err(.BadName(`The name has ${name.count()} characters. The limit is 40.`))
  }
  return .Ok(name)
}

impl Trip {
  fn free(self): int {
    return self.seats - self.guests.length
  }

  fn signUp(&self, text: string): Result<void, Refusal> {
    const name = try checkName(text)
    if (self.guests.includes(name)) {
      return .Err(.AlreadyThere(name))
    }
    if (self.free() <= 0) {
      return .Err(.Full(self.title))
    }
    self.guests.push(name)
    return .Ok()
  }
}

test "a name is trimmed and has 1 to 40 characters" {
  assertEqual(checkName("  Ana "), .Ok("Ana"))
  assertEqual(checkName(" "), .Err(.BadName("Please write your name.")))
  assertEqual(checkName("é".repeat(40)), .Ok("é".repeat(40)))
  assert(checkName("é".repeat(41)) is .Err)
}

test "a trip takes each guest once, while there are seats" {
  let trip: Trip = { id: 1, title: "River", seats: 2 }
  assertEqual(trip.signUp("Ana"), .Ok())
  assertEqual(trip.signUp(" Ana"), .Err(.AlreadyThere("Ana")))
  assertEqual(trip.signUp("Bo"), .Ok())
  assertEqual(trip.signUp("Eva"), .Err(.Full("River")))
  assertEqual(trip.guests, ["Ana", "Bo"])
}
```

Three decisions are worth a look:

- **A refusal is an enum, not a text.** The service chooses a status from it, and the page
  gets words with `message()`. A new variant is then an error in each `match` that forgets
  it, in both programs.
- **`checkName` is a function of its own.** The page calls it for a quick answer without a
  request. The service calls it again, inside `signUp`, because anybody can send a request
  without your page.
- **The rule lives on the type.** `signUp` is the only code that adds a guest, so no caller
  can forget the number of seats.

<!-- test: shell -->
```sh
(cd shared && canoa test --target ts)
```

<!-- test: stdout -->
```text
ok a name is trimmed and has 1 to 40 characters
ok a trip takes each guest once, while there are seats
```

## Step 2: one view for two programs

**Goal:** the HTML of the trips, written once.

The service writes the trips into the page, so a reader sees them before a script runs.
After a sign-up, the page writes them again. With two programs in two languages, you would
write this HTML twice, and one copy would grow old. Here it is one function in the shared
package, `shared/src/view.cn`:

<!-- test: write shared/src/view.cn -->
```canoa
import * as html from "std:html"
import { Trip } from "./trip"

// The trips as HTML. The service writes them, and the page writes them again after a change.
export fn tripList(trips: Trip[]): string {
  return trips.map(tripCard).join("\n")
}

fn tripCard(trip: Trip): string {
  const guests = trip.guests.map((name) => `<li>${html.escape(name)}</li>`).join("")
  return `<section>
<h2>${html.escape(trip.title)}</h2>
<p>${seats(trip.free())}</p>
<ul>${guests}</ul>
${trip.free() > 0 ? form(trip.id) : ""}</section>`
}

fn form(id: int): string {
  return `<form data-trip="${id}" method="post" action="/trips/${id}/guests">
<input name="name" aria-label="Your name" placeholder="Your name" autocomplete="name">
<button>Sign up</button>
</form>
`
}

fn seats(free: int): string {
  return match (free) {
    0 => "no free seat",
    1 => "1 free seat",
    _ => `${free} free seats`,
  }
}

test "names are escaped, and a full trip has no form" {
  const text = tripList([{ id: 1, title: "Q&A", seats: 1, guests: ["<b>Ana</b>"] }])
  assert(text.includes("<h2>Q&amp;A</h2>"), text)
  assert(text.includes("<li>&lt;b&gt;Ana&lt;/b&gt;</li>"), text)
  assert(text.includes("no free seat"), text)
  assert(!text.includes("<form"), text)
}
```

`html.escape` replaces `&`, `<`, `>` and the two quotes. A template string does not do it
for you: `${trip.title}` puts the text into the HTML as it is. So every text that comes from
a person goes through `html.escape`, and the test signs up somebody who tries to write a
tag.

Each form carries the number of its trip in `data-trip`. The script reads it in step 6. The
attributes `method` and `action` serve a browser that runs no script;
[Go further](#go-further) answers them.

<!-- test: shell -->
```sh
(cd shared && canoa fmt --check 2> /dev/null && canoa test --target ts)
```

<!-- test: stdout -->
```text
ok a name is trimmed and has 1 to 40 characters
ok a trip takes each guest once, while there are seats
ok names are escaped, and a full trip has no form
```

## Step 3: the service as a function

**Goal:** every answer of the service, with no network.

<!-- test: write server/canoa.json -->
```json
{
  "name": "server",
  "src": "src",
  "main": "main.cn",
  "dependencies": { "shared": "../shared" },
  "targets": {
    "rust": {},
    "ts": { "platform": "node" },
    "swift": { "module": "Server" },
    "kotlin": { "package": "trips.server", "platform": "jvm" }
  }
}
```

The line `dependencies` names the folder of the shared package. Its modules are then
`shared/trip` and `shared/view`.

The document around the trips is `server/src/page.cn`:

<!-- test: write server/src/page.cn -->
```canoa
import * as html from "std:html"
import { Trip } from "shared/trip"
import { tripList } from "shared/view"

const style = "body { font: 1rem/1.5 system-ui; margin: 2rem auto; max-width: 32rem; padding: 0 1rem }"

// The whole document. It shows the trips before any script runs.
export fn page(title: string, trips: Trip[]): string {
  const name = html.escape(title)
  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${name}</title>
<style>${style}</style>
<script type="module" src="/assets/entry.js"></script>
</head>
<body>
<h1>${name}</h1>
<p id="message" role="status"></p>
<main id="trips">
${tripList(trips)}
</main>
</body>
</html>
`
}
```

The handler is an `async` function from a request to a response, as in
[chapter 27](27-http.md#a-handler-is-a-function). The module `server/src/api.cn`:

<!-- test: write server/src/api.cn -->
```canoa
import * as http from "std:http"
import { Refusal, SignUp, Trip } from "shared/trip"
import { page } from "./page"

let trips: Trip[] = [
  { id: 1, title: "River at sunrise", seats: 3, guests: ["Ana"] },
  { id: 2, title: "Lake & islands", seats: 1 },
]

export async fn handle(request: http.Request): http.Response {
  const { method, path } = request
  const id = path.stripPrefix("/api/trips/")?.stripSuffix("/guests")
  if (id != null) {
    return method == "POST" ? signUp(int.parse(id), request) : notAllowed()
  }
  return match (path) {
    "/" => method == "GET" ? http.Response.html(200, page("Canoe trips", trips)) : notAllowed(),
    "/api/trips" => method == "GET" ? http.Response.json(200, trips) : notAllowed(),
    _ => http.Response.text(404, "not found"),
  }
}

fn signUp(id: int?, request: http.Request): http.Response {
  const { name } = match (request.json<SignUp>()) {
    .Ok(form) => form,
    .Err({ path, message }) => {
      return http.Response.text(400, `${path}: ${message}`)
    }
  }
  const at = trips.findIndex((trip) => trip.id == id) ?? return refused(.NoSuchTrip)
  return match (trips[at].signUp(name)) {
    .Ok(_) => http.Response.json(201, trips),
    .Err(refusal) => refused(refusal),
  }
}

fn refused(refusal: Refusal): http.Response {
  const status = match (refusal) {
    .BadName(_) => 422,
    .NoSuchTrip => 404,
    .Full(_) | .AlreadyThere(_) => 409,
  }
  return http.Response.json(status, refusal)
}

fn notAllowed(): http.Response {
  return http.Response.text(405, "this method is not allowed")
}

async fn ask(method: string, path: string, body: string = ""): [int, string] {
  const headers = http.Headers()
  const response = await handle({ method, path, query: "", headers, body: body.bytes() })
  return [response.status, response.text() ?? "not UTF-8"]
}

test "the page holds the trips" {
  const [status, text] = await ask("GET", "/")
  assertEqual(status, 200)
  assert(text.includes("<h2>Lake &amp; islands</h2>"), text)
}

test "a sign-up is added, and refused the second time" {
  const before = trips
  const eva = `{"name": " Eva "}`
  assertEqual((await ask("POST", "/api/trips/2/guests", eva))[0], 201)
  assertEqual(trips[1].guests, ["Eva"])
  assertEqual(await ask("POST", "/api/trips/2/guests", eva), [
    409,
    `{"kind":"AlreadyThere","name":"Eva"}`,
  ])
  const bo = `{"name": "Bo"}`
  assertEqual(await ask("POST", "/api/trips/2/guests", bo), [
    409,
    `{"kind":"Full","title":"Lake & islands"}`,
  ])
  assertEqual(await ask("POST", "/api/trips/9/guests", bo), [404, `{"kind":"NoSuchTrip"}`])
  trips = before
}

test "wrong requests have a status" {
  const blank = `{"kind":"BadName","reason":"Please write your name."}`
  assertEqual(await ask("POST", "/api/trips/1/guests", `{"name": " "}`), [422, blank])
  assertEqual(await ask("POST", "/api/trips/1/guests", "{}"), [400, "$.name: missing field"])
  assertEqual((await ask("DELETE", "/api/trips"))[0], 405)
  assertEqual((await ask("GET", "/nothing"))[0], 404)
}
```

The handler knows paths, methods and statuses. It knows no rule: `trips[at].signUp(name)`
decides, and `refused` turns the reason into a status and JSON. The `match` in `refused`
lists every variant, so a new reason cannot leave without a status.

`trips` is a module variable. It lives as long as the process, which is enough for this
chapter. The second test changes it and puts the old value back, so the order of the tests
does not matter.

A first `server/src/main.cn` asks the handler for the page and prints it:

<!-- test: write server/src/main.cn -->
```canoa
import * as http from "std:http"
import { handle } from "./api"

export async fn main() {
  const headers = http.Headers()
  const response = await handle({ method: "GET", path: "/", query: "", headers, body: "".bytes() })
  print(response.text() ?? "")
}
```

<!-- test: shell -->
```sh
(cd server && canoa run --target ts 2> /dev/null) | sed -n '/<main/,/<\/section>/p'
```

<!-- test: stdout -->
```text
<main id="trips">
<section>
<h2>River at sunrise</h2>
<p>2 free seats</p>
<ul><li>Ana</li></ul>
<form data-trip="1" method="post" action="/trips/1/guests">
<input name="name" aria-label="Your name" placeholder="Your name" autocomplete="name">
<button>Sign up</button>
</form>
</section>
```

You can already see it in a browser: run `canoa run --target ts > index.html` in the folder
`server`, then open the file.

Nothing so far belongs to one platform. With no `--target`, `canoa test` runs the tests on
all four targets and compares the results:

<!-- test: shell -->
```sh
(cd server && canoa test)
```

<!-- test: stdout -->
```text
ok the page holds the trips
ok a sign-up is added, and refused the second time
ok wrong requests have a status
```

## Step 4: serve it

**Goal:** the same function behind a port.

The new `server/src/main.cn`:

<!-- test: write server/src/main.cn -->
```canoa
import * as env from "std:env"
import * as http from "std:http"
import { handle } from "./api"

#if (rust) {
  // The scripts of the page. Only names of this form reach the file system.
  extern fn readFile(path: string): Result<string, Error> { rust`std::fs::read_to_string(path)` }

  fn asset(name: string): http.Response {
    const plain = name.chars().every((c) => c >= 'a' && c <= 'z' || c == '_' || c == '.')
    const text = plain && name.endsWith(".js") ? readFile(`../page/dist/${name}`).ok() : null
    if (text == null) {
      return http.Response.text(404, "not found")
    }
    const headers = http.Headers([["content-type", "text/javascript; charset=utf-8"]])
    return { status: 200, headers, body: text.bytes() }
  }

  async fn app(request: http.Request): http.Response {
    const name = request.path.stripPrefix("/assets/")
    return name == null ? await handle(request) : asset(name)
  }

  async fn serve(): int {
    const port = int.parse(env.get("PORT") ?? "8080") ?? 8080
    print(`http://127.0.0.1:${port}`)
    match (await http.serve({ port, host: "127.0.0.1" }, app)) {
      .Ok(_) => {
        return 0
      }
      .Err(error) => {
        print(`cannot listen: ${error.message}`)
        return 1
      }
    }
  }
}

export async fn main(): int {
  #if (rust) {
    return await serve()
  } #else {
    print("the server runs on Rust: canoa run --target rust")
    return 1
  }
}
```

`http.serve` exists on Rust only, so the code that calls it stands in `#if (rust)`. The
function `main` stands outside, because a function with that name must exist on each target
of the project. The other targets are there for the tests, and they say so when somebody
starts them.

`app` puts one more path before the handler: `/assets/`, for the scripts of the page that
step 7 makes. The standard library of 0.1 has no files, so `readFile` is one line of Rust.
The result type `Result<string, Error>` turns a failure of Rust into an `Err`.

A path in a request is text from a stranger. `asset` accepts letters from `a` to `z`, `_`
and `.`, and nothing else. A name with a `/` never reaches the file system, so
`/assets/../canoa.json` is a 404.

<!-- test: shell -->
```sh
(cd server && canoa fmt --check 2> /dev/null && canoa check 2> /dev/null && echo "no error")
(cd server && canoa run --target ts 2> /dev/null) || echo "status $?"
```

<!-- test: stdout -->
```text
no error
the server runs on Rust: canoa run --target rust
status 1
```

A server runs until you stop it, so start this one by hand. Cargo downloads the HTTP crates
at the first start and compiles them, which takes a while:

```sh
cd server
canoa run --target rust
```

Then, in a second terminal:

```sh
curl http://127.0.0.1:8080/api/trips
curl --data '{"name": "Eva"}' http://127.0.0.1:8080/api/trips/2/guests
curl --data '{"name": "Eva"}' http://127.0.0.1:8080/api/trips/2/guests
```

The first two answer with the list of trips. The third answers with the refusal,
`{"kind":"AlreadyThere","name":"Eva"}`. The address `http://127.0.0.1:8080` in a browser
shows the page. Its buttons do not work yet: the browser asks for a script and gets a 404.
Stop the server with Ctrl+C. When the port 8080 is in use, set another:
`PORT=8090 canoa run --target rust`.

## Step 5: what the page decides

**Goal:** the logic of the page, with no page.

<!-- test: write page/canoa.json -->
```json
{
  "name": "page",
  "src": "src",
  "main": "main.cn",
  "dependencies": { "shared": "../shared" },
  "targets": {
    "ts": { "platform": "browser", "out": "build" }
  }
}
```

The platform is `browser`. Only TypeScript is a target here, because no other target of
Canoa runs in a browser. `out` is the folder for the generated files.

A page does two things that can be wrong: it makes a request, and it understands an answer.
Both are functions from a value to a value, in `page/src/client.cn`:

<!-- test: write page/src/client.cn -->
```canoa
import * as http from "std:http"
import * as json from "std:json"
import { checkName, Refusal, SignUp, Trip } from "shared/trip"

// The request for one more guest, or the reason why it is not sent.
export fn request(trip: int, text: string): Result<http.FetchOptions, string> {
  const form: SignUp = { name: try checkName(text).mapErr((refusal) => refusal.message()) }
  return .Ok({
    url: `/api/trips/${trip}/guests`,
    method: "POST",
    headers: http.Headers([["content-type", "application/json"]]),
    body: json.encode(form).bytes(),
    timeoutMs: 10000,
  })
}

// The new list of trips, or a text for the person at the page.
export fn answer(result: Result<http.Response, http.HttpError>): Result<Trip[], string> {
  const response = try result.mapErr((_) => "The service does not answer. Try again.")
  if (response.status < 300) {
    return response.json<Trip[]>().mapErr((_) => "The service sent something else.")
  }
  const refusal = response.json<Refusal>().ok()
  return .Err(refusal?.message() ?? `The service failed with the status ${response.status}.`)
}

test "a blank name is not sent" {
  assertEqual(request(1, " ").err(), "Please write your name.")
  const options = request(2, " Ana ").ok()!
  assertEqual(options.url, "/api/trips/2/guests")
  assert(options.body == `{"name":"Ana"}`.bytes())
}

test "each answer becomes trips or a text" {
  const trips: Trip[] = [{ id: 1, title: "River", seats: 2 }]
  assertEqual(answer(.Ok(http.Response.json(201, trips))), .Ok(trips))
  const full: Refusal = .Full("River")
  assertEqual(
    answer(.Ok(http.Response.json(409, full))),
    .Err("There is no free seat on \"River\"."),
  )
  assertEqual(
    answer(.Ok(http.Response.text(500, "internal error"))),
    .Err("The service failed with the status 500."),
  )
  assertEqual(
    answer(.Err({ kind: .Network, message: "refused" })),
    .Err("The service does not answer. Try again."),
  )
}
```

`request` uses `checkName` of the shared package, so the page and the service agree on what
a name is. `answer` has four cases, and the test has one check for each: a new list, a
refusal, a failure with no refusal in it, and no answer at all.

The address `/api/trips/1/guests` has no host. That works in a browser, which completes it
with the address of the page. Elsewhere `http.fetch` answers it with the error `InvalidUrl`.

A project for the browser still runs its tests in Node.js, which is fine for code that
touches no element:

<!-- test: write page/src/main.cn -->
```canoa
export fn main() {}
```

<!-- test: shell -->
```sh
(cd page && canoa test)
```

<!-- test: stdout -->
```text
ok a blank name is not sent
ok each answer becomes trips or a text
```

## Step 6: the page itself

**Goal:** connect the logic to the elements.

The new `page/src/main.cn`:

<!-- test: write page/src/main.cn -->
```canoa
import * as http from "std:http"
import { Trip } from "shared/trip"
import { tripList } from "shared/view"
import { document, HTMLFormElement } from "ts:global"
import { answer, request } from "./client"

extern fn savedName(): string? { ts`localStorage.getItem("name")` }

extern fn saveName(name: string) { ts`localStorage.setItem("name", name)` }

fn say(text: string) {
  document.getElementById("message")!.textContent = text
}

fn fillNames() {
  const name = savedName() ?? return
  document
    .querySelectorAll("input")
    .forEach((input) => {
      input.value = name
    })
}

fn show(trips: Trip[]) {
  document.getElementById("trips")!.innerHTML = tripList(trips)
  fillNames()
}

async fn signUp(trip: int, name: string) {
  const options = match (request(trip, name)) {
    .Ok(options) => options,
    .Err(text) => {
      say(text)
      return
    }
  }
  say("Sending ...")
  match (answer(await http.fetch(options))) {
    .Ok(trips) => {
      saveName(name)
      show(trips)
      say("You are on the list.")
    }
    .Err(text) => say(text),
  }
}

export fn main() {
  fillNames()
  document.getElementById("trips")!.addEventListener("submit", (event) => {
    event.preventDefault()
    const form = event.target as HTMLFormElement
    const trip: string? = form.getAttribute("data-trip")
    const name: string = form.querySelector("input")!.value
    spawn signUp(int.parse(trip ?? "") ?? 0, name)
  })
}
```

Here Canoa meets the types of TypeScript ([chapter 25](25-typescript-libraries.md) has the
details):

- `import { document, HTMLFormElement } from "ts:global"` brings in names that a browser
  has.
- `getElementById` can return `null`. The `!` says that the element is there. When it is
  not, the program traps at this line and not somewhere later.
- `const name: string = ...` gives a foreign value a Canoa type. From there on it is an
  ordinary string.
- An `extern fn` holds a line of TypeScript. The result `string?` covers the `null` of
  `localStorage`.

And three decisions about the page:

- **One listener on `main`, not one for each form.** `show` replaces the forms, and a
  listener on a form would go with it. The event `submit` travels up to `main`, which stays.
- **`spawn` starts the request.** The listener is not `async`: it must call `preventDefault`
  and return. `spawn` starts the task and does not wait for it.
- **`innerHTML` is safe here for one reason:** the text comes from `tripList`, and
  `tripList` escapes every name and every title.

<!-- test: shell -->
```sh
(cd page && canoa fmt --check 2> /dev/null && canoa check 2> /dev/null && echo "no error")
```

<!-- test: stdout -->
```text
no error
```

Without the part `2> /dev/null` you see two warnings. The second one matters:
`TypeScript target code was not checked`, because the project has no `typescript` package.
Canoa itself does not know which members an element has. A wrong name such as `innerHTLM`
passes until TypeScript looks at it.

For that, install `typescript` in the folder `page` (`npm install --save-dev typescript`)
and write a `tsconfig.json`:

```json
{
  "extends": "./.canoa/tsconfig.json",
  "compilerOptions": { "lib": ["es2025", "dom", "dom.iterable"] },
  "include": ["src"]
}
```

Then `canoa check` runs TypeScript too, and shows its errors at the place in your Canoa
file:

```txt
error[CN4601]: TS2551: Property 'innerHTLM' does not exist on type 'HTMLElement'. Did you mean 'innerHTML'?
  --> src/main.cn:25:3
```

The installation needs the npm registry, so the checks of this page do not include it.

## Step 7: from Canoa to the browser

**Goal:** files that a browser can load.

<!-- test: shell -->
```sh
(cd page && canoa build 2> /dev/null && find build -name "*.ts" | sort)
```

<!-- test: stdout -->
```text
build/cn_deps/shared/src/trip.cn.ts
build/cn_deps/shared/src/view.cn.ts
build/cn_rt.ts
build/src/client.cn.ts
build/src/main.cn.ts
```

There is one TypeScript file for each module, the shared package included, and `cn_rt.ts`
with the runtime. Node.js runs such files directly. A browser does not: it wants JavaScript.
Usually a bundler does this step. The Vite plugin of Canoa is in the repository, but its npm
package is not published yet, so a short script does the work here.

The script removes the types with a function of Node.js, puts all files into one folder, and
corrects the imports. Write it as `page/bundle.mjs`:

<!-- test: write page/bundle.mjs -->
```js
import { globSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { dirname, join } from "node:path/posix";

// build/src/main.cn.ts becomes dist/src_main.cn.js: no types, and one flat folder.
const flat = (path) => path.replaceAll("/", "_").replace(/ts$/, "js");

mkdirSync("dist", { recursive: true });
for (const file of globSync("**/*.ts", { cwd: "build" })) {
  const code = stripTypeScriptTypes(readFileSync(join("build", file), "utf8"));
  const linked = code.replace(/^((?:import|export) .* from )"(\.[^"]+)"/gm, (_, start, path) => {
    return `${start}"./${flat(join(dirname(file), path))}"`;
  });
  writeFileSync(join("dist", flat(file)), linked);
}
writeFileSync("dist/entry.js", 'import { cn_main } from "./src_main.cn.js";\n\ncn_main();\n');
```

The last line writes the entry. A generated `main.cn.ts` starts nothing by itself. It
exports `cn_main`, and the program that hosts it decides when to call it.

<!-- test: shell -->
```sh
(cd page && node --disable-warning=ExperimentalWarning bundle.mjs && ls dist)
```

<!-- test: stdout -->
```text
cn_deps_shared_src_trip.cn.js
cn_deps_shared_src_view.cn.js
cn_rt.js
entry.js
src_client.cn.js
src_main.cn.js
```

Node.js still calls `stripTypeScriptTypes` experimental, and the option hides that warning.

Does the script work? A browser is a slow way to ask. The page needs only a few things from
it, so a test can bring its own: three elements, a form, a store and a service. Write it as
`page/test.mjs`:

<!-- test: write page/test.mjs -->
```js
// The page without a browser: three elements, a form and a service, all of them small fakes.
import assert from "node:assert/strict";
import { setTimeout } from "node:timers/promises";

const message = { textContent: "" };
const input = { value: "Ana" };
const trips = { innerHTML: "", addEventListener: (_, listener) => (trips.submit = listener) };
const form = { getAttribute: () => "1", querySelector: () => input };
const saved = new Map();

globalThis.document = {
  baseURI: "http://localhost/",
  getElementById: (id) => (id === "trips" ? trips : message),
  querySelectorAll: () => [input],
};
globalThis.localStorage = {
  getItem: (key) => saved.get(key) ?? null,
  setItem: (key, value) => saved.set(key, value),
};
globalThis.fetch = async (url, { method }) => {
  assert.equal(`${method} ${url}`, "POST http://localhost/api/trips/1/guests");
  return Response.json([{ id: 1, title: "River", seats: 1, guests: ["Ana"] }], { status: 201 });
};

await import("./dist/entry.js");
trips.submit({ preventDefault() {}, target: form });
await setTimeout(20);
assert.equal(message.textContent, "You are on the list.");
assert.match(trips.innerHTML, /<li>Ana<\/li>/);
assert.equal(saved.get("name"), "Ana");
console.log("the page works");
```

<!-- test: shell -->
```sh
(cd page && node test.mjs)
```

<!-- test: stdout -->
```text
the page works
```

This test runs the real script from the event to the new list. It does not prove that your
fakes behave like a browser. For that you need the browser.

## Step 8: run both

**Goal:** the whole application, by hand.

The commands from an empty start, in the folder `trips`:

```sh
cd page
canoa build
node --disable-warning=ExperimentalWarning bundle.mjs
cd ../server
canoa run --target rust
```

The folder matters: the server reads `../page/dist` from where it was started. Open
`http://127.0.0.1:8080` and try these:

1. Sign up with an empty name. The message comes at once, and the server sees no request.
2. Sign up as `Ana` for the first trip. The page asks, and the service refuses with 409.
3. Sign up as `<b>Bo</b>`. The list shows the text, and nothing is bold.
4. Take the last seat of the second trip. Its form is gone.
5. Load the page again. The list is still there, now written by the server, and your name is
   in the field.

After a change in `page` or `shared`, build and bundle again and reload the page. The server
reads the scripts at each request, so it can go on. After a change in `server` or `shared`,
start the server again. That also empties the lists.

These steps need a browser, so the checks of this page do not include them.

**With Vite.** When the npm package is published, or when you pack it from a checkout, the
script `bundle.mjs` is not needed. Vite compiles the page, reloads it after each edit, and
sends the requests of the API to the server. The document then comes from Vite and not from
the service, so the page needs three things more: an `index.html` with the elements
`message` and `trips`, an `entry.ts` that calls `cn_main`, and a request for `/api/trips` at
the start. The configuration:

```ts
// vite.config.ts
import { defineConfig } from "vite";
import canoa from "canoa/vite";

export default defineConfig({
  plugins: [canoa()],
  server: { proxy: { "/api": "http://127.0.0.1:8080" } },
});
```

This part is not tested here. `canoa new trips --template workspace` writes a project of
this form, with a shared package and a folder for each platform.
[Chapter 28](28-toolchain.md#vite-and-bun) has more about the plugin.

## What you built

| Module | Runs in | Tested on |
| --- | --- | --- |
| `shared/trip.cn`, `shared/view.cn` | server and page | any target |
| `server/page.cn`, `server/api.cn` | server | all four targets |
| `server/main.cn` | server | by hand |
| `page/client.cn` | page | Node.js |
| `page/main.cn` | page | Node.js with fakes, and by hand |

One package holds the types, the rules and the HTML. A change of `Trip` or of `Refusal`
reaches both programs, and the compiler names the places that must follow. The two files
that touch a platform hold no rule.

The program is a start, not a service for the public. It forgets everything when it stops.
It has no accounts, so anybody can sign up anybody. It does not check which site a request
comes from. It listens on `127.0.0.1`, which only your own computer can reach, and it should
stay there until this is solved.

## Go further

1. **Without a script.** Answer the plain form of a browser that runs no script, at
   `POST /trips/1/guests`.
2. **Follow the others.** Let the page ask for the trips every few seconds, so that it shows
   the sign-ups of other people.
3. **Cancel.** Add `DELETE /api/trips/1/guests/Ana`. Put the rule on `Trip`, and add a
   `Refusal` for a name that is not on the list. A name in a path arrives encoded.
4. **A waiting list.** Let a full trip take names that move up when somebody cancels. How
   does the view say it?
5. **Keep the data.** Write the trips to a file as JSON after each change, with a second
   `extern fn`, and read them at the start. What does the service answer when the file
   cannot be written?
6. **A page for each trip.** Serve `/trips/2` with one trip and a title of its own.
7. **Another server.** Give the same handler to Node.js or to Kotlin, as
   [chapter 27](27-http.md#serve-it-from-another-target) does.

<details>
<summary>Answer to 1: without a script</summary>

A browser sends the form as the text `name=Eva`, not as JSON. The new module translates it
and lets the handler do the work, so no rule is written twice. After a success it answers
with 303 and the address of the page. The browser then loads the page with `GET`, and a
reload does not send the form again.

The module `server/src/forms.cn`:

<!-- test: write server/src/forms.cn -->
```canoa
import * as html from "std:html"
import * as http from "std:http"
import { Refusal, SignUp } from "shared/trip"
import { handle } from "./api"

// The whole service: the forms of a browser with no script, and all the rest.
export async fn handleAll(request: http.Request): http.Response {
  const isForm = request.method == "POST" && request.path.startsWith("/trips/")
  return isForm ? await answerForm(request) : await handle(request)
}

// The handler of the API does the work. This function only translates.
async fn answerForm(request: http.Request): http.Response {
  const { method, path, headers, body } = request
  const signUp: SignUp = { name: field(string.fromUtf8(body) ?? "", "name") ?? "" }
  const json = http.Response.json(200, signUp).body
  const response = await handle({ method, path: `/api${path}`, query: "", headers, body: json })
  if (response.status == 201) {
    return { status: 303, headers: http.Headers([["location", "/"]]), body: "".bytes() }
  }
  const reason = response.json<Refusal>().ok()?.message() ?? "This did not work."
  const text = `<!doctype html>\n<p>${html.escape(reason)}</p>\n<p><a href="/">Back</a></p>\n`
  return http.Response.html(response.status, text)
}

// One value of a form such as `name=Ana+Maria&seat=3`.
fn field(form: string, name: string): string? {
  for (const pair of form.split("&")) {
    const value = pair.stripPrefix(`${name}=`)
    if (value != null) {
      return decode(value)
    }
  }
  return null
}

// "caf%C3%A9+1" is "café 1". A broken escape gives null.
fn decode(text: string): string? {
  const parts = text.replaceAll("+", " ").split("%")
  let bytes = parts[0].bytes().toArray()
  for (const part of parts.slice(1)) {
    bytes.push(hexByte(part.slice(0, 2)) ?? return null)
    bytes.push(...part.slice(2).bytes().toArray())
  }
  return string.fromUtf8(Bytes.from(bytes))
}

fn hexByte(pair: string): u8? {
  const digits = pair.toLowerCase().chars().map((c) => "0123456789abcdef".indexOf(string(c)))
  return digits.length == 2
    ? u8((digits[0] ?? return null) * 16 + (digits[1] ?? return null))
    : null
}

test "a form is read" {
  assertEqual(field("seat=3&name=caf%C3%A9+%26+co", "name"), "café & co")
  assertEqual(field("name=50%", "name"), null)
  assertEqual(field("seat=3", "name"), null)
}

test "a form leads back to the page, or gives a reason" {
  const request: http.Request = {
    method: "POST",
    path: "/trips/1/guests",
    query: "",
    headers: http.Headers(),
    body: "name=Zo%C3%AB".bytes(),
  }
  assertEqual((await handleAll(request)).status, 303)
  const second = await handleAll(request)
  assertEqual(second.status, 409)
  assert((second.text() ?? "").includes("Zoë is on the list already."))
}
```

In `server/src/main.cn`, import `handleAll` from `./forms` in place of `handle`, and call it
in `app`:

```txt
return name == null ? await handleAll(request) : asset(name)
```

<!-- test: shell -->
```sh
sed -i 's/{ handle } from "\.\/api"/{ handleAll } from ".\/forms"/; s/handle(request)/handleAll(request)/' server/src/main.cn
(cd server && canoa check 2> /dev/null && canoa test --target ts | tail -2)
```

<!-- test: stdout -->
```text
ok a form is read
ok a form leads back to the page, or gives a reason
```

To try it, turn JavaScript off in the browser, or send a form with `curl`:

```sh
curl --include --data-urlencode "name=Zoë" http://127.0.0.1:8080/trips/1/guests
```

</details>

<details>
<summary>Answer to 2: follow the others</summary>

The module `page/src/follow.cn` is a task that never ends. It gets two functions from
`main`, so it knows no element:

<!-- test: write page/src/follow.cn -->
```canoa
import * as http from "std:http"
import * as time from "std:time"
import { Trip } from "shared/trip"

// Asks for the trips every 5 seconds, and shows them when they changed.
export async fn follow(busy: () => bool, show: (trips: Trip[]) => void) {
  let last: Trip[] = []
  while (true) {
    await time.sleep(5000)
    const response = (await http.fetch({ url: "/api/trips", timeoutMs: 5000 })).ok() ?? continue
    const trips = response.json<Trip[]>().ok() ?? continue
    if (trips != last && !busy()) {
      last = trips
      show(last)
    }
  }
}
```

`trips != last` compares the whole lists by value, so the page changes only when there is
something new. `continue` skips a round in which the service did not answer. `busy` is there
because `show` writes the forms again: a name that somebody is typing would be lost.

In `page/src/main.cn`, add the import, the function `busy`, and one line in `main`:

<!-- test: shell -->
```sh
cat > change.sed <<'END'
/^import .* from "\.\/client"$/a import { follow } from "./follow"
/^export fn main/i fn busy(): bool {\
  const tag: string? = document.activeElement?.tagName\
  return tag == "INPUT"\
}\

/^  document\.getElementById("trips")!\.addEventListener/i \  spawn follow(busy, show)
END
sed -i -f change.sed page/src/main.cn
(cd page && canoa fmt --check 2> /dev/null) && sed -n '/^fn busy/,/spawn follow/p' page/src/main.cn
```

<!-- test: stdout -->
```text
fn busy(): bool {
  const tag: string? = document.activeElement?.tagName
  return tag == "INPUT"
}

export fn main() {
  fillNames()
  spawn follow(busy, show)
```

<!-- test: shell -->
```sh
cd page
canoa check 2> /dev/null && canoa build 2> /dev/null
node --disable-warning=ExperimentalWarning bundle.mjs && ls dist | grep follow
```

<!-- test: stdout -->
```text
src_follow.cn.js
```

Open the page in two windows and sign up in one of them. The other shows the new guest after
about 5 seconds, unless one of its fields has the focus.

</details>

---

[Previous: Project: an inventory](31-project-inventory.md) · [Contents](README.md) · [Next: Cheat sheet](33-cheat-sheet.md)
