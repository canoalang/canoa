// Hand-written as the Rust emitter would print 04-ssr-table.canoa (draft 1 read by the letter).
#![forbid(unsafe_code)]
#![allow(dead_code)]
#[macro_use]
#[path = "cn_rt.rs"]
mod cn_rt;
use cn_rt::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub score: f64,
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub title: String,
    pub rows: Vec<Row>,
}

pub fn make_page(n: i64) -> Page {
    let mut rows: Vec<Row> = Vec::new();
    for i in 0..n {
        // binding: the conditional is a temporary -> MOVE
        let name = if i % 10 == 3 { template!("Tom & \"Jerry\" <", i, ">") } else { template!("User ", i) };
        // literal -> MOVE; field `name`: a local at its last use -> MOVE; `email`: temporary -> MOVE
        rows.push(Row { id: i, name: name, email: template!("user", i, "@example.com"), score: i as f64 * 0.5, active: i % 3 == 0 });
    }
    Page { title: "Users <all>".to_string(), rows: rows } // `rows`: last use -> MOVE
}

// &w -> &mut TextWriter; text: read-only -> &str
fn write_escaped(w: &mut TextWriter, text: &str) {
    if !(text.contains("&") || text.contains("<") || text.contains(">") || text.contains("\"")) {
        w.write(text); // read-only parameter of write: no copy
        return;
    }
    w.write(&text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace("\"", "&quot;"));
}

fn render_cell(w: &mut TextWriter, text: &str) {
    w.write("<td>");
    write_escaped(w, text); // `&w` of an `&` parameter: a reborrow
    w.write("</td>");
}

fn render_row(w: &mut TextWriter, row: &Row) {
    // By the letter of STR4 a template is one String (a temporary); `write` then reads it.
    // FINDING F4-1: one allocation and one extra copy of the text for each template written.
    w.write(&template!("<tr class=\"", if row.active { "on" } else { "off" }, "\"><td>", row.id, "</td>"));
    render_cell(w, &row.name); // read-only argument: a view of a field
    render_cell(w, &row.email);
    w.write(&template!("<td>", row.score, "</td></tr>\n"));
}

fn render_page(w: &mut TextWriter, page: &Page) {
    w.write("<h1>");
    write_escaped(w, &page.title);
    w.write(&template!("</h1>\n<table data-rows=\"", page.rows.len() as i64, "\">\n"));
    for row in &page.rows {
        render_row(w, row);
    }
    w.write("</table>\n");
}

pub fn render(page: &Page) -> String {
    let mut w = TextWriter::new();
    render_page(&mut w, page);
    // return: `toString` has a read-only receiver and an owned result -> the buffer is COPIED.
    // FINDING F4-2: `w` is at its last use; a reasonable developer expects a move.
    w.to_text()
}

pub fn main() {
    let page = make_page(1000);
    let html = render(&page);
    // split: the result is owned -> every line is a new String
    let lines: Vec<String> = html.split("\n").map(|s| s.to_string()).collect();
    println!("{}", lines.len());
    println!("{}", lines[0]);
    println!("{}", lines[1]);
    println!("{}", lines[2]);
    println!("{}", lines[5]);
    println!("{}", lines[1001]);
    println!("{}", str_len(&html));
}
