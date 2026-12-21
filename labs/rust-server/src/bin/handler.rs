//! The reference of lab L3: a hand-written hyper handler that does the work of `examples/api` for
//! `GET /`, `GET /api/todos` and `GET /api/summary`, on one current-thread runtime.
//! `PORT` is the port (default 8080); the server listens on 127.0.0.1.

use std::{convert::Infallible, env, fmt::Write, net::SocketAddr};

use http_body_util::Full;
use hyper::{
    Method, Request, Response, StatusCode,
    body::{Bytes, Incoming},
    header::{CONTENT_TYPE, HeaderValue},
    server::conn::http1,
    service::service_fn,
};
use hyper_util::rt::TokioIo;
use tokio::net::TcpListener;

struct Todo {
    id: u64,
    title: &'static str,
    done: bool,
}

const TODOS: [Todo; 2] = [
    Todo { id: 1, title: "Write the shared package", done: false },
    Todo { id: 2, title: "Start the server", done: true },
];

/// The text of a JSON string, as `std:json` writes it: the two quotes, `\\`, and the controls below U+0020.
fn json_string(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if c < ' ' => write!(out, "\\u{:04x}", c as u32).unwrap(),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn html_escape(out: &mut String, text: &str) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
}

fn todos_json(todos: &[Todo]) -> String {
    let mut out = String::from("[");
    for (i, todo) in todos.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        write!(out, "{{\"id\":{},\"title\":", todo.id).unwrap();
        json_string(&mut out, todo.title);
        write!(out, ",\"done\":{}}}", todo.done).unwrap();
    }
    out.push(']');
    out
}

/// `{"total":2,"done":1,"share":0.5,"next":"..."}`: `next` is the first open todo, or `null`.
fn summary_json(todos: &[Todo]) -> String {
    let done = todos.iter().filter(|todo| todo.done).count();
    let share = if todos.is_empty() { 0.0 } else { done as f64 / todos.len() as f64 };
    let mut out = format!("{{\"total\":{},\"done\":{done},\"share\":{share},\"next\":", todos.len());
    match todos.iter().find(|todo| !todo.done) {
        Some(todo) => json_string(&mut out, todo.title),
        None => out.push_str("null"),
    }
    out.push('}');
    out
}

fn page(todos: &[Todo]) -> String {
    let done = todos.iter().filter(|todo| todo.done).count();
    let mut out = String::from("<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><title>Todos</title>");
    write!(out, "<h1>{done} of {} done</h1>", todos.len()).unwrap();
    if let Some(todo) = todos.iter().find(|todo| !todo.done) {
        out.push_str("<p>Next: ");
        html_escape(&mut out, todo.title);
        out.push_str("</p>");
    }
    out.push_str("<ul>");
    for todo in todos {
        out.push_str(if todo.done { "<li class=\"done\">" } else { "<li>" });
        html_escape(&mut out, todo.title);
        out.push_str("</li>");
    }
    out.push_str("</ul></html>\n");
    out
}

fn reply(status: StatusCode, kind: &'static str, body: String) -> Response<Full<Bytes>> {
    let mut response = Response::new(Full::new(Bytes::from(body)));
    *response.status_mut() = status;
    response.headers_mut().insert(CONTENT_TYPE, HeaderValue::from_static(kind));
    response
}

async fn handle(request: Request<Incoming>) -> Result<Response<Full<Bytes>>, Infallible> {
    let path = request.uri().path();
    let known = matches!(path, "/" | "/api/todos" | "/api/summary");
    Ok(if !known {
        reply(StatusCode::NOT_FOUND, "text/plain; charset=utf-8", "not found".into())
    } else if request.method() != Method::GET {
        reply(StatusCode::METHOD_NOT_ALLOWED, "text/plain; charset=utf-8", "This method is not allowed.".into())
    } else {
        match path {
            "/" => reply(StatusCode::OK, "text/html; charset=utf-8", page(&TODOS)),
            "/api/todos" => reply(StatusCode::OK, "application/json", todos_json(&TODOS)),
            _ => reply(StatusCode::OK, "application/json", summary_json(&TODOS)),
        }
    })
}

fn main() {
    let port: u16 = env::var("PORT").ok().and_then(|port| port.parse().ok()).unwrap_or(8080);
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {
        let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], port))).await.unwrap();
        println!("http://127.0.0.1:{port}");
        loop {
            let Ok((stream, _)) = listener.accept().await else { continue };
            tokio::spawn(async move {
                // A connection that breaks ends alone.
                let _ = http1::Builder::new().serve_connection(TokioIo::new(stream), service_fn(handle)).await;
            });
        }
    });
}
