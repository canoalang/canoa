// The TypeScript SSR gap, taken apart: writer shape against escape check.
// Run: bun run bench/ssr-writer-variants.ts   |   node bench/ssr-writer-variants.ts
//   V1 = ts/04-ssr-table.ts: TextWriter is an object with one string, the check is four `includes`
//   V2 = V1 with a regex check;  V3 = hand structure (one template for each row) with `includes`
//   V4 = no writer object: the string goes through parameters and results;  V5 = an array of parts and `join`
import * as g0 from "../ts/04-ssr-table.ts"
type Row = g0.Row; type Page = g0.Page
type W = { buf: string }
const RE = /[&<>"]/
function escRe(s: string): string { return RE.test(s) ? s.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;") : s }
function escInc(s: string): string { return (s.includes("&") || s.includes("<") || s.includes(">") || s.includes('"')) ? s.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;") : s }
// V2: generated structure, regex check
function weRe(w: W, t: string): void { w.buf += escRe(t) }
function cellRe(w: W, t: string): void { w.buf += "<td>"; weRe(w, t); w.buf += "</td>" }
function rowRe(w: W, row: Row): void { w.buf += `<tr class="${row.active ? "on" : "off"}"><td>${row.id}</td>`; cellRe(w, row.name); cellRe(w, row.email); w.buf += `<td>${row.score}</td></tr>\n` }
function renderV2(page: Page): string { const w = { buf: "" }; w.buf += "<h1>"; weRe(w, page.title); w.buf += `</h1>\n<table data-rows="${page.rows.length}">\n`; for (const row of page.rows) rowRe(w, row); w.buf += "</table>\n"; return w.buf }
// V3: hand structure, includes check
function renderV3(page: Page): string { let out = `<h1>${escInc(page.title)}</h1>\n<table data-rows="${page.rows.length}">\n`; for (const row of page.rows) { out += `<tr class="${row.active ? "on" : "off"}"><td>${row.id}</td><td>${escInc(row.name)}</td><td>${escInc(row.email)}</td><td>${row.score}</td></tr>\n` } return out + "</table>\n" }
// V4: generated structure, string threaded through returns (no writer object)
function we4(w: string, t: string): string { return w + escInc(t) }
function cell4(w: string, t: string): string { w += "<td>"; w = we4(w, t); w += "</td>"; return w }
function row4(w: string, row: Row): string { w += `<tr class="${row.active ? "on" : "off"}"><td>${row.id}</td>`; w = cell4(w, row.name); w = cell4(w, row.email); w += `<td>${row.score}</td></tr>\n`; return w }
function renderV4(page: Page): string { let w = ""; w += "<h1>"; w = we4(w, page.title); w += `</h1>\n<table data-rows="${page.rows.length}">\n`; for (const row of page.rows) w = row4(w, row); w += "</table>\n"; return w }
// V5: generated structure, array of parts joined at the end
type WA = { parts: string[] }
function we5(w: WA, t: string): void { w.parts.push(escInc(t)) }
function cell5(w: WA, t: string): void { w.parts.push("<td>"); we5(w, t); w.parts.push("</td>") }
function row5(w: WA, row: Row): void { w.parts.push(`<tr class="${row.active ? "on" : "off"}"><td>${row.id}</td>`); cell5(w, row.name); cell5(w, row.email); w.parts.push(`<td>${row.score}</td></tr>\n`) }
function renderV5(page: Page): string { const w: WA = { parts: [] }; w.parts.push("<h1>"); we5(w, page.title); w.parts.push(`</h1>\n<table data-rows="${page.rows.length}">\n`); for (const row of page.rows) row5(w, row); w.parts.push("</table>\n"); return w.parts.join("") }
let sink = 0
function measure(f: () => string): number { let best = Infinity; for (let run = 0; run < 20; run++) { const t0 = performance.now(); for (let i = 0; i < 200; i++) { const s = f(); sink += s.charCodeAt(s.length >> 1) } const dt = (performance.now() - t0) * 1e3 / 200; if (run >= 5 && dt < best) best = dt } return best }
const page = g0.makePage(1000)
for (const [n, f] of [["V1 g0 (object writer, includes)", () => g0.render(page)], ["V2 object writer, regex", () => renderV2(page)], ["V3 hand structure, includes", () => renderV3(page)], ["V4 string threaded, includes", () => renderV4(page)], ["V5 parts array + join, includes", () => renderV5(page)]] as const) console.log(n.padEnd(34), measure(f).toFixed(1))
if (sink === 0) console.log("")
