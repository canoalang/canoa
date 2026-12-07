// Hand-written as the TypeScript emitter would print 04-ssr-table.canoa (draft 1 read by the letter).
import { idx, print, strLen, TextWriter_new, type TextWriter } from "./cn_rt.ts"

export type Row = { id: number; name: string; email: string; score: number; active: boolean }
export type Page = { title: string; rows: Row[] }

export function makePage(n: number): Page {
  let rows: Row[] = []
  for (let i = 0; i < n; i++) {
    const name = i % 10 === 3 ? `Tom & "Jerry" <${i}>` : `User ${i}`
    rows.push({ id: i, name: name, email: `user${i}@example.com`, score: i * 0.5, active: i % 3 === 0 })
  }
  return { title: "Users <all>", rows: rows }
}

// &w: the writer is a mutable object, passed itself (VAL6). text: read-only.
function writeEscaped(w: TextWriter, text: string): void {
  if (!(text.includes("&") || text.includes("<") || text.includes(">") || text.includes('"'))) {
    w.buf += text
    return
  }
  w.buf += text.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;")
}

function renderCell(w: TextWriter, text: string): void {
  w.buf += "<td>"
  writeEscaped(w, text)
  w.buf += "</td>"
}

function renderRow(w: TextWriter, row: Row): void {
  w.buf += `<tr class="${row.active ? "on" : "off"}"><td>${row.id}</td>`
  renderCell(w, row.name)
  renderCell(w, row.email)
  w.buf += `<td>${row.score}</td></tr>\n`
}

function renderPage(w: TextWriter, page: Page): void {
  w.buf += "<h1>"
  writeEscaped(w, page.title)
  w.buf += `</h1>\n<table data-rows="${page.rows.length}">\n`
  for (const row of page.rows) {
    renderRow(w, row)
  }
  w.buf += "</table>\n"
}

export function render(page: Page): string {
  let w = TextWriter_new()
  renderPage(w, page)
  return w.buf // a string is shared: no copy exists
}

export function main(): void {
  const page = makePage(1000)
  const html = render(page)
  const lines = html.split("\n")
  print(lines.length)
  print(idx(lines, 0))
  print(idx(lines, 1))
  print(idx(lines, 2))
  print(idx(lines, 5))
  print(idx(lines, 1001))
  print(strLen(html))
}

if (import.meta.main) main()
