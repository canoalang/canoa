// The part `http` of the runtime: written after `cn_rt_task.rs` when a module calls `http.serve`.

// ----- `http.serve` (prelude 19.5) -----

type CnHandler = std::rc::Rc<dyn for<'a> Fn(&'a CnRequest) -> CnFuture<'a, CnResponse>>;
type CnHttpBody = http_body_util::Full<hyper::body::Bytes>;

/// How long the server waits for a client: for the head of a request, for the next part of a body, and for a client
/// that does not read its response (CD-prelude-49).
const HTTP_WAIT: std::time::Duration = std::time::Duration::from_secs(30);
/// The largest body without `maxBodyBytes`: 2 MiB.
const HTTP_BODY: i64 = 2 << 20;

pub async fn http_serve(options: &CnServeOptions, handler: &CnHandler) -> Result<(), CnHttpError> {
    let Ok(port) = u16::try_from(options.port) else {
        trap("conversion out of range");
    };
    let Ok(limit) = usize::try_from(options.maxBodyBytes.unwrap_or(HTTP_BODY)) else {
        trap("invalid argument");
    };
    let host = options.host.as_deref().unwrap_or("0.0.0.0");
    let listener = match tokio::net::TcpListener::bind((host, port)).await {
        Ok(listener) => listener,
        Err(error) => {
            return Err(CnHttpError {
                kind: CnHttpErrorKind::Network,
                message: error.to_string(),
            });
        }
    };
    loop {
        let Ok((stream, _)) = listener.accept().await else {
            // For example too many open files: the next connection may succeed.
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            continue;
        };
        let handler = handler.clone();
        tokio::task::spawn_local(async move {
            let answer = hyper::service::service_fn(move |request| http_answer(request, handler.clone(), limit));
            // A connection that breaks ends alone.
            let _ = hyper::server::conn::http1::Builder::new()
                .timer(hyper_util::rt::TokioTimer::new())
                .header_read_timeout(HTTP_WAIT)
                .serve_connection(
                    CnHttpStream { io: hyper_util::rt::TokioIo::new(stream), full: None, end: None },
                    answer,
                )
                .await;
        });
    }
}

/// A connection that fails when a write waits longer than `HTTP_WAIT`, and that closes in two steps: a socket that
/// closes with bytes to read resets the connection, and the client loses the response (413, 408).
struct CnHttpStream {
    io: hyper_util::rt::TokioIo<tokio::net::TcpStream>,
    /// The end of the wait, while the client does not read.
    full: Option<std::pin::Pin<Box<tokio::time::Sleep>>>,
    /// The end of the wait for the client to close, after the last response.
    end: Option<std::pin::Pin<Box<tokio::time::Sleep>>>,
}

impl CnHttpStream {
    fn limit<T>(
        &mut self,
        cx: &mut std::task::Context<'_>,
        write: std::task::Poll<std::io::Result<T>>,
    ) -> std::task::Poll<std::io::Result<T>> {
        if write.is_ready() {
            self.full = None;
            return write;
        }
        let end = self.full.get_or_insert_with(|| Box::pin(tokio::time::sleep(HTTP_WAIT)));
        std::future::Future::poll(end.as_mut(), cx).map(|()| Err(std::io::ErrorKind::TimedOut.into()))
    }
}

impl hyper::rt::Read for CnHttpStream {
    fn poll_read(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buffer: hyper::rt::ReadBufCursor<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.io).poll_read(cx, buffer)
    }
}

impl hyper::rt::Write for CnHttpStream {
    fn poll_write(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        bytes: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        let write = std::pin::Pin::new(&mut self.io).poll_write(cx, bytes);
        self.limit(cx, write)
    }
    fn poll_flush(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.io).poll_flush(cx)
    }
    fn poll_shutdown(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        use std::{future::Future, task::Poll::Ready};
        if self.end.is_none() {
            std::task::ready!(std::pin::Pin::new(&mut self.io).poll_shutdown(cx))?;
        }
        let end = self.end.get_or_insert_with(|| Box::pin(tokio::time::sleep(HTTP_WAIT)));
        if end.as_mut().poll(cx).is_ready() {
            return Ready(Ok(()));
        }
        // Drops what the client still sends, until it closes.
        let mut bytes = [0; 8192];
        loop {
            let mut buffer = tokio::io::ReadBuf::new(&mut bytes);
            let stream = std::pin::Pin::new(self.io.inner_mut());
            std::task::ready!(tokio::io::AsyncRead::poll_read(stream, cx, &mut buffer))?;
            if buffer.filled().is_empty() {
                return Ready(Ok(()));
            }
        }
    }
    fn is_write_vectored(&self) -> bool {
        self.io.is_write_vectored()
    }
    fn poll_write_vectored(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        parts: &[std::io::IoSlice<'_>],
    ) -> std::task::Poll<std::io::Result<usize>> {
        let write = std::pin::Pin::new(&mut self.io).poll_write_vectored(cx, parts);
        self.limit(cx, write)
    }
}

/// The whole body, or the response to a client that sends too much, stops, or breaks the format.
async fn http_body(
    mut body: hyper::body::Incoming,
    limit: usize,
) -> Result<Vec<u8>, hyper::Response<CnHttpBody>> {
    use hyper::StatusCode;
    let large = || Err(http_plain(StatusCode::PAYLOAD_TOO_LARGE, "body too large"));
    if hyper::body::Body::size_hint(&body).lower() > limit as u64 {
        return large();
    }
    let mut bytes = Vec::new();
    // Most requests have no body, and they need no timer.
    if hyper::body::Body::is_end_stream(&body) {
        return Ok(bytes);
    }
    loop {
        let Ok(part) = tokio::time::timeout(HTTP_WAIT, http_body_util::BodyExt::frame(&mut body)).await else {
            return Err(http_plain(StatusCode::REQUEST_TIMEOUT, "timeout"));
        };
        let part = match part {
            None => return Ok(bytes),
            Some(Err(_)) => return Err(http_plain(StatusCode::BAD_REQUEST, "invalid body")),
            Some(Ok(part)) => part,
        };
        // Trailers are no data.
        let Ok(part) = part.into_data() else { continue };
        if part.len() > limit - bytes.len() {
            return large();
        }
        bytes.extend_from_slice(&part);
    }
}

fn http_plain(status: hyper::StatusCode, text: &'static str) -> hyper::Response<CnHttpBody> {
    let mut out = hyper::Response::new(CnHttpBody::from(text));
    *out.status_mut() = status;
    let content = hyper::header::HeaderValue::from_static("text/plain; charset=utf-8");
    out.headers_mut().insert(hyper::header::CONTENT_TYPE, content);
    out
}

/// One request: the handler runs in its own task, so a client that leaves does not stop it.
async fn http_answer(
    request: hyper::Request<hyper::body::Incoming>,
    handler: CnHandler,
    limit: usize,
) -> Result<hyper::Response<CnHttpBody>, std::convert::Infallible> {
    let (head, body) = request.into_parts();
    let body = match http_body(body, limit).await {
        Ok(body) => body,
        Err(response) => return Ok(response),
    };
    let request = http_request(&head, body);
    let task = tokio::task::spawn_local(async move { http_response(handler(&request).await) });
    let line = match task.await {
        Ok(response) => return Ok(response),
        // The task catches a trap.
        Err(error) => match error.try_into_panic() {
            Ok(payload) => trap_line(&*payload),
            Err(_) => "canoa: trap: foreign exception".to_string(),
        },
    };
    cn_flush();
    let _ = std::io::stderr().lock().write_all(format!("{line}\n").as_bytes());
    Ok(http_plain(hyper::StatusCode::INTERNAL_SERVER_ERROR, "internal error"))
}

/// The `Request` of section 19.1: no part is decoded, and the names of the headers are in ascending order.
fn http_request(head: &hyper::http::request::Parts, body: Vec<u8>) -> CnRequest {
    let uri = &head.uri;
    // The target of `CONNECT` is an authority alone.
    let path = match uri.authority() {
        Some(authority) if uri.scheme().is_none() => authority.as_str(),
        _ => uri.path(),
    };
    let mut entries: Vec<(String, String)> = Vec::new();
    for name in head.headers.keys() {
        let mut text = String::new();
        for (index, value) in head.headers.get_all(name).iter().enumerate() {
            text.push_str(if index == 0 { "" } else { ", " });
            text.push_str(&String::from_utf8_lossy(value.as_bytes()));
        }
        entries.push((name.as_str().into(), text));
    }
    entries.sort();
    CnRequest {
        method: head.method.as_str().into(),
        path: path.into(),
        query: uri.query().unwrap_or_default().into(),
        headers: CnHeaders { cn_entries: entries },
        body,
    }
}

/// A response that cannot be written is a trap in the handler. A status below 200 is no final response.
fn http_response(response: CnResponse) -> hyper::Response<CnHttpBody> {
    let status = u16::try_from(response.status).ok().filter(|status| (200..600).contains(status));
    let Some(status) = status.and_then(|status| hyper::StatusCode::from_u16(status).ok()) else {
        trap("conversion out of range");
    };
    let mut out = hyper::Response::new(CnHttpBody::from(response.body));
    *out.status_mut() = status;
    for (name, value) in response.headers.cn_entries {
        let name = hyper::header::HeaderName::from_bytes(name.as_bytes());
        let value = hyper::header::HeaderValue::from_maybe_shared(hyper::body::Bytes::from(value));
        let (Ok(name), Ok(value)) = (name, value) else {
            trap("invalid argument");
        };
        // hyper writes both from the body.
        if name != hyper::header::CONTENT_LENGTH && name != hyper::header::TRANSFER_ENCODING {
            out.headers_mut().append(name, value);
        }
    }
    out
}
