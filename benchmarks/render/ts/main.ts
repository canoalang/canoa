const n = Number(process.argv[2]);
if (process.argv.length !== 3 || !Number.isInteger(n) || n < 0 || n > 1_000_000) {
  throw new Error("size must be an integer from 0 to 1000000");
}
type Row = { id: number; name: string; email: string; score: number; active: boolean };

function makeName(i: number): string {
  if (i % 10 === 3) return `Tom & "Jerry" <${i}>`;
  if (i % 10 === 7) return `O'Neil ${i}`;
  return `User ${i}`;
}

// One scan; the text is returned as it is when nothing needs a change.
function escape(text: string): string {
  let out = "";
  let last = 0;
  for (let i = 0; i < text.length; i++) {
    let entity: string;
    switch (text.charCodeAt(i)) {
      case 38: entity = "&amp;"; break;
      case 60: entity = "&lt;"; break;
      case 62: entity = "&gt;"; break;
      case 34: entity = "&quot;"; break;
      case 39: entity = "&#39;"; break;
      default: continue;
    }
    out += text.slice(last, i) + entity;
    last = i + 1;
  }
  return last === 0 ? text : out + text.slice(last);
}

function cell(text: string): string {
  return `<td>${escape(text)}</td>`;
}

function renderRow(row: Row): string {
  return `<tr class="${row.active ? "on" : "off"}"><td>${row.id}</td>${cell(row.name)}${cell(row.email)}<td>${row.score}</td></tr>\n`;
}

function renderPage(title: string, rows: Row[]): string {
  let out = `<h1>${escape(title)}</h1>\n<table data-rows="${rows.length}">\n`;
  for (const row of rows) out += renderRow(row);
  return out + "</table>\n";
}

const rows: Row[] = [];
for (let i = 0; i < n; i++) {
  rows.push({ id: i, name: makeName(i), email: `user${i}@example.com`, score: i % 100, active: i % 3 === 0 });
}
console.log(renderPage("Users <all>", rows).length);
