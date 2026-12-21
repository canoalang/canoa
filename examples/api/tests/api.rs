//! Native tests: one `public` function of Canoa, and the server over a real connection.
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::{thread, time::Duration};

use api::canoa::page::page;
use api::canoa::shared::todo::{Todo, summary};

/// The server in its own process. Its end stops the process, also when a test fails.
struct Server(Child, u16);

impl Drop for Server {
    fn drop(&mut self) {
        self.0.kill().ok();
        self.0.wait().ok();
    }
}

impl Server {
    fn start() -> Self {
        let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let mut command = Command::new(env!("CARGO_BIN_EXE_api"));
        let server = Self(
            command
                .env("PORT", port.to_string())
                .stdout(Stdio::null())
                .spawn()
                .unwrap(),
            port,
        );
        for _ in 0..200 {
            if TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_ok() {
                return server;
            }
            thread::sleep(Duration::from_millis(50));
        }
        panic!("the server does not answer on port {port}");
    }

    fn ask(&self, line: &str, body: &str) -> String {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, self.1)).unwrap();
        let length = body.len();
        write!(stream, "{line} HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\ncontent-length: {length}\r\n\r\n{body}").unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer
    }
}

#[test]
fn rust_calls_the_page_function() {
    let todos = [Todo {
        id: 1,
        title: "a < b".into(),
        done: false,
    }];
    let text = page(&todos, &summary(&todos));
    assert!(
        text.contains("<h1>0 of 1 done</h1><p>Next: a &lt; b</p><ul><li>a &lt; b</li></ul>"),
        "{text}"
    );
}

#[test]
fn the_server_keeps_its_list() {
    let server = Server::start();
    let added = server.ask("POST /api/todos", r#"{"title":"Olá"}"#);
    assert!(added.starts_with("HTTP/1.1 201 "), "{added}");
    let page = server.ask("GET /", "");
    assert!(
        page.starts_with("HTTP/1.1 200 ") && page.contains("<li>Olá</li>"),
        "{page}"
    );
    assert!(server.ask("GET /none", "").starts_with("HTTP/1.1 404 "));
}
