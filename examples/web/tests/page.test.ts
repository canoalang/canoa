// Runs the built page (`vite build`) in a DOM on Node, against a list that this test keeps.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { setTimeout } from "node:timers/promises";
import { Window } from "happy-dom";

const html = readFileSync(new URL("../dist/index.html", import.meta.url), "utf8");
const script = /src="(\/assets\/[^"]+\.js)"/.exec(html)?.[1];
assert(script, "dist/index.html names no script");

const page = new Window({ url: "http://localhost:4173/" });
page.document.body.innerHTML = '<main id="app"></main>';
page.localStorage.setItem("only-open", "yes");
for (const name of ["window", "document", "localStorage", "Node", "Element", "HTMLElement", "Comment", "Event"] as const) {
  Object.defineProperty(globalThis, name, { configurable: true, value: page[name] });
}

const todos = [{ id: 1, title: "a", done: true }, { id: 2, title: "<b>", done: false }];
const sent: string[] = [];
globalThis.fetch = async (input, init) => {
  sent.push(`${init?.method} ${input} ${init?.body ? await new Response(init.body).text() : ""}`);
  if (init?.method === "POST") todos.push({ id: 3, title: "c", done: false });
  return Response.json(todos);
};

const app = page.document.querySelector("#app")!;
const texts = () => Array.from(app.querySelectorAll("h1, .error, li span"), (part) => part.textContent);

test("the page shows, adds and filters todos", async () => {
  await import(new URL(`../dist${script}`, import.meta.url).href);
  await setTimeout(50);
  assert.deepEqual(texts(), ["1 of 2 done", "", "<b>"]);

  const title = app.querySelector("input")!;
  const add = app.querySelector("form button")! as unknown as HTMLElement;
  add.click();
  assert.deepEqual(texts(), ["1 of 2 done", "The title is empty.", "<b>"]);
  title.value = "c";
  title.dispatchEvent(new page.Event("input", { bubbles: true }));
  add.click();
  await setTimeout(50);
  assert.deepEqual(texts(), ["1 of 3 done", "", "<b>", "c"]);

  (app.querySelector("input[type=checkbox]") as unknown as HTMLElement).click();
  assert.deepEqual(texts(), ["1 of 3 done", "", "a", "<b>", "c"]);
  assert.equal(page.localStorage.getItem("only-open"), "no");
  assert.deepEqual(sent, [
    "GET http://localhost:4173/api/todos ",
    'POST http://localhost:4173/api/todos {"title":"c"}',
  ]);
});
