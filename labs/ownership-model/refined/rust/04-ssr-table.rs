// 04-ssr-table.canoa under the REFINED rules (labs/ownership-model/README.md, section 2).
// Only the functions whose code changes are here; the rest comes from rust/04-ssr-table.rs.
//   R9: a template written to a TextWriter pushes its parts into the writer (no temporary String).
//   R6: `w.toString()` where `w` is an owner at its last use is a MOVE of the buffer.
// The refined TypeScript is the same text as ts/04-ssr-table.ts.
#![forbid(unsafe_code)]
#![allow(dead_code)]
#[macro_use]
#[path = "../../rust/cn_rt.rs"]
mod cn_rt;
#[path = "../../rust/04-ssr-table.rs"]
mod base;
pub use base::{Page, Row, make_page};
use cn_rt::*;

fn write_escaped(w: &mut TextWriter, text: &str) {
    if !(text.contains("&") || text.contains("<") || text.contains(">") || text.contains("\"")) {
        w.write(text);
        return;
    }
    w.write(&text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace("\"", "&quot;"));
}

fn render_cell(w: &mut TextWriter, text: &str) {
    w.write("<td>");
    write_escaped(w, text);
    w.write("</td>");
}

fn render_row(w: &mut TextWriter, row: &Row) {
    write_template!(w, "<tr class=\"", if row.active { "on" } else { "off" }, "\"><td>", row.id, "</td>");
    render_cell(w, &row.name);
    render_cell(w, &row.email);
    write_template!(w, "<td>", row.score, "</td></tr>\n");
}

fn render_page(w: &mut TextWriter, page: &Page) {
    w.write("<h1>");
    write_escaped(w, &page.title);
    write_template!(w, "</h1>\n<table data-rows=\"", page.rows.len() as i64, "\">\n");
    for row in &page.rows {
        render_row(w, row);
    }
    w.write("</table>\n");
}

pub fn render(page: &Page) -> String {
    let mut w = TextWriter::new();
    render_page(&mut w, page);
    w.into_text() // `w`: an owner at its last use -> MOVE of the buffer
}

pub fn main() {
    let page = make_page(1000);
    let html = render(&page);
    let lines: Vec<String> = html.split("\n").map(|s| s.to_string()).collect();
    println!("{}", lines.len());
    println!("{}", lines[0]);
    println!("{}", lines[1]);
    println!("{}", lines[2]);
    println!("{}", lines[5]);
    println!("{}", lines[1001]);
    println!("{}", str_len(&html));
}
