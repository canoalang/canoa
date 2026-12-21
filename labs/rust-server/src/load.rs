//! The load tool of lab L3: a closed-loop HTTP/1.1 client over keep-alive connections.
//!
//! Each connection sends one request, reads the whole answer, and sends the next one, until the run
//! ends. The tool does no pipelining, follows no redirect, and reads only `Content-Length` bodies
//! (hyper writes the answers of both servers that way). It counts a request when the status line has
//! the expected status; a request with another status or no answer is a failure of the run.

use std::{
    sync::atomic::{AtomicU64, Ordering::Relaxed},
    time::{Duration, Instant},
};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

pub struct Run {
    pub requests: u64,
    pub seconds: f64,
}

impl Run {
    pub fn throughput(&self) -> f64 {
        self.requests as f64 / self.seconds
    }
}

/// The text of a GET request that keeps the connection alive.
pub fn get(path: &str) -> Vec<u8> {
    format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n").into_bytes()
}

/// One answer: the status and the body.
pub struct Answer {
    pub status: u16,
    pub body: Vec<u8>,
}

/// Reads one answer from `stream`; `buffer` holds the bytes that are already read.
async fn read_answer(stream: &mut TcpStream, buffer: &mut Vec<u8>) -> Result<Answer, String> {
    let mut chunk = [0u8; 8192];
    let head_end = loop {
        if let Some(at) = buffer.windows(4).position(|w| w == b"\r\n\r\n") {
            break at + 4;
        }
        match stream.read(&mut chunk).await {
            Ok(0) => return Err("the server closed the connection".into()),
            Ok(n) => buffer.extend_from_slice(&chunk[..n]),
            Err(error) => return Err(error.to_string()),
        }
    };
    let head = String::from_utf8_lossy(&buffer[..head_end]).into_owned();
    let status = head.split_whitespace().nth(1).and_then(|s| s.parse().ok()).ok_or("no status line")?;
    let length = head
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("content-length").then(|| value.trim().parse::<usize>().ok())?
        })
        .ok_or("no content-length")?;
    while buffer.len() < head_end + length {
        match stream.read(&mut chunk).await {
            Ok(0) => return Err("the server closed the connection".into()),
            Ok(n) => buffer.extend_from_slice(&chunk[..n]),
            Err(error) => return Err(error.to_string()),
        }
    }
    let body = buffer[head_end..head_end + length].to_vec();
    buffer.drain(..head_end + length);
    Ok(Answer { status, body })
}

/// One request on a new connection.
pub async fn once(addr: &str, request: &[u8]) -> Result<Answer, String> {
    let mut stream = TcpStream::connect(addr).await.map_err(|e| e.to_string())?;
    stream.write_all(request).await.map_err(|e| e.to_string())?;
    read_answer(&mut stream, &mut Vec::new()).await
}

/// Runs `connections` connections for `length`, and counts the answers that have `expect` as status.
pub async fn run(addr: &str, request: &[u8], expect: u16, connections: usize, length: Duration) -> Result<Run, String> {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    COUNT.store(0, Relaxed);
    // All connections are open before the clock starts.
    let mut streams = Vec::new();
    for _ in 0..connections {
        let stream = TcpStream::connect(addr).await.map_err(|e| e.to_string())?;
        stream.set_nodelay(true).map_err(|e| e.to_string())?;
        streams.push(stream);
    }
    let start = Instant::now();
    let deadline = start + length;
    let tasks: Vec<_> = streams
        .into_iter()
        .map(|mut stream| {
            let request = request.to_vec();
            tokio::spawn(async move {
                let mut buffer = Vec::new();
                while Instant::now() < deadline {
                    stream.write_all(&request).await.map_err(|e| e.to_string())?;
                    let answer = read_answer(&mut stream, &mut buffer).await?;
                    if answer.status != expect {
                        return Err(format!("status {} instead of {expect}", answer.status));
                    }
                    COUNT.fetch_add(1, Relaxed);
                }
                Ok::<(), String>(())
            })
        })
        .collect();
    for task in tasks {
        task.await.map_err(|e| e.to_string())??;
    }
    Ok(Run { requests: COUNT.load(Relaxed), seconds: start.elapsed().as_secs_f64() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn counts_only_the_expected_status() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                tokio::spawn(async move {
                    let mut buffer = [0u8; 1024];
                    while stream.read(&mut buffer).await.unwrap_or(0) > 0 {
                        // A body that arrives in two writes.
                        stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nab").await.unwrap();
                        stream.write_all(b"cde").await.unwrap();
                    }
                });
            }
        });
        let answer = once(&addr, &get("/")).await.unwrap();
        assert_eq!((answer.status, answer.body.as_slice()), (200, b"abcde".as_slice()));
        let run = run(&addr, &get("/"), 200, 4, Duration::from_millis(100)).await.unwrap();
        assert!(run.requests > 0);
        assert_eq!(super::run(&addr, &get("/"), 404, 1, Duration::from_millis(100)).await.err().unwrap(), "status 200 instead of 404");
    }
}
