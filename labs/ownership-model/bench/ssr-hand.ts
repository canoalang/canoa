// Idiomatic hand-written TypeScript for the SSR task (the comparison side of the measurements).
export type Row = { id: number; name: string; email: string; score: number; active: boolean }
export type Page = { title: string; rows: Row[] }

const NEEDS_ESCAPE = /[&<>"]/

function esc(s: string): string {
  return NEEDS_ESCAPE.test(s) ? s.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;") : s
}

/** One string, `+=` in a loop, one template for each row. */
export function render(page: Page): string {
  let out = `<h1>${esc(page.title)}</h1>\n<table data-rows="${page.rows.length}">\n`
  for (const row of page.rows) {
    out += `<tr class="${row.active ? "on" : "off"}"><td>${row.id}</td><td>${esc(row.name)}</td><td>${esc(row.email)}</td><td>${row.score}</td></tr>\n`
  }
  return out + "</table>\n"
}

/** `map` and `join`, as most TypeScript is written. */
export function renderJoin(page: Page): string {
  const rows = page.rows.map(
    (row) => `<tr class="${row.active ? "on" : "off"}"><td>${row.id}</td><td>${esc(row.name)}</td><td>${esc(row.email)}</td><td>${row.score}</td></tr>\n`,
  )
  return `<h1>${esc(page.title)}</h1>\n<table data-rows="${page.rows.length}">\n${rows.join("")}</table>\n`
}
