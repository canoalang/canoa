// Idiomatic hand-written Rust for the SSR task (the comparison side of the measurements).
#![allow(dead_code)]
use std::fmt::Write as _;

pub struct Row {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub score: f64,
    pub active: bool,
}

pub struct Page {
    pub title: String,
    pub rows: Vec<Row>,
}

pub fn make_page(n: i64) -> Page {
    let rows = (0..n)
        .map(|i| Row {
            id: i,
            name: if i % 10 == 3 { format!("Tom & \"Jerry\" <{i}>") } else { format!("User {i}") },
            email: format!("user{i}@example.com"),
            score: i as f64 * 0.5,
            active: i % 3 == 0,
        })
        .collect();
    Page { title: "Users <all>".to_string(), rows }
}

/// Decimal digits of an integer (what the `itoa` crate does). The generated code has the same helper.
fn push_i64(out: &mut String, v: i64) {
    let mut buf = [0u8; 20];
    let mut i = buf.len();
    let mut n = v.unsigned_abs();
    loop {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    if v < 0 {
        out.push('-');
    }
    for &b in &buf[i..] {
        out.push(b as char);
    }
}

/// One pass over the bytes; writes straight into the output.
fn escape_into(out: &mut String, s: &str) {
    let mut last = 0;
    for (i, b) in s.bytes().enumerate() {
        let rep = match b {
            b'&' => "&amp;",
            b'<' => "&lt;",
            b'>' => "&gt;",
            b'"' => "&quot;",
            _ => continue,
        };
        out.push_str(&s[last..i]);
        out.push_str(rep);
        last = i + 1;
    }
    out.push_str(&s[last..]);
}

/// The same escape algorithm as the Canoa program (four `contains`, then four `replace`).
fn escape_into_same(out: &mut String, s: &str) {
    if !(s.contains('&') || s.contains('<') || s.contains('>') || s.contains('"')) {
        out.push_str(s);
        return;
    }
    out.push_str(&s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;"));
}

fn render_with(page: &Page, esc: fn(&mut String, &str)) -> String {
    let mut out = String::with_capacity(page.rows.len() * 96 + 64);
    out.push_str("<h1>");
    esc(&mut out, &page.title);
    out.push_str("</h1>\n<table data-rows=\"");
    push_i64(&mut out, page.rows.len() as i64);
    out.push_str("\">\n");
    for row in &page.rows {
        out.push_str(if row.active { "<tr class=\"on\"><td>" } else { "<tr class=\"off\"><td>" });
        push_i64(&mut out, row.id);
        out.push_str("</td><td>");
        esc(&mut out, &row.name);
        out.push_str("</td><td>");
        esc(&mut out, &row.email);
        let _ = write!(out, "</td><td>{}</td></tr>\n", row.score);
    }
    out.push_str("</table>\n");
    out
}

pub fn render(page: &Page) -> String {
    render_with(page, escape_into)
}

pub fn render_same_escape(page: &Page) -> String {
    render_with(page, escape_into_same)
}
