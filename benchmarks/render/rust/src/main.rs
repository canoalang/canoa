#![forbid(unsafe_code)]

use std::fmt::Write;

struct Row {
    id: i64,
    name: String,
    email: String,
    score: i64,
    active: bool,
}

fn make_name(i: i64) -> String {
    match i % 10 {
        3 => format!("Tom & \"Jerry\" <{i}>"),
        7 => format!("O'Neil {i}"),
        _ => format!("User {i}"),
    }
}

// One scan; the text is copied in pieces between the characters that need an entity.
fn escape(out: &mut String, text: &str) {
    let mut last = 0;
    for (i, byte) in text.bytes().enumerate() {
        let entity = match byte {
            b'&' => "&amp;",
            b'<' => "&lt;",
            b'>' => "&gt;",
            b'"' => "&quot;",
            b'\'' => "&#39;",
            _ => continue,
        };
        out.push_str(&text[last..i]);
        out.push_str(entity);
        last = i + 1;
    }
    out.push_str(&text[last..]);
}

fn cell(out: &mut String, text: &str) {
    out.push_str("<td>");
    escape(out, text);
    out.push_str("</td>");
}

fn render_row(out: &mut String, row: &Row) {
    let class = if row.active { "on" } else { "off" };
    write!(out, "<tr class=\"{class}\"><td>{}</td>", row.id).unwrap();
    cell(out, &row.name);
    cell(out, &row.email);
    write!(out, "<td>{}</td></tr>\n", row.score).unwrap();
}

fn render_page(out: &mut String, title: &str, rows: &[Row]) {
    out.push_str("<h1>");
    escape(out, title);
    write!(out, "</h1>\n<table data-rows=\"{}\">\n", rows.len()).unwrap();
    for row in rows {
        render_row(out, row);
    }
    out.push_str("</table>\n");
}

fn main() {
    let n: i64 = std::env::args()
        .nth(1)
        .expect("size argument")
        .parse()
        .expect("integer size");
    assert!((0..=1_000_000).contains(&n));
    let rows: Vec<Row> = (0..n)
        .map(|i| Row {
            id: i,
            name: make_name(i),
            email: format!("user{i}@example.com"),
            score: i % 100,
            active: i % 3 == 0,
        })
        .collect();
    let mut out = String::new();
    render_page(&mut out, "Users <all>", &rows);
    println!("{}", out.len());
}
