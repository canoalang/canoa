// The part `http` of the runtime: written after `cn_rt_task.rs` when a module calls `http.serve`.

// ----- `http.serve` (prelude 19.5) -----

type CnHandler = std::rc::Rc<dyn for<'a> Fn(&'a CnRequest) -> CnFuture<'a, CnResponse>>;
type CnHttpBody = http_body_util::Full<hyper::body::Bytes>;

pub async fn http_serve(options: &CnServeOptions, handler: &CnHandler) -> Result<(), CnHttpError> {
    let Ok(port) = u16::try_from(options.port) else {
        trap("conversion out of range");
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
            let answer = hyper::service::service_fn(move |request| http_answer(request, handler.clone()));
            // A connection that breaks ends alone.
            let _ = hyper::server::conn::http1::Builder::new()
                .serve_connection(hyper_util::rt::TokioIo::new(stream), answer)
                .await;
        });
    }
}

/// One request: the handler runs in its own task, so a client that leaves does not stop it.
async fn http_answer(
    request: hyper::Request<hyper::body::Incoming>,
    handler: CnHandler,
) -> Result<hyper::Response<CnHttpBody>, hyper::Error> {
    let (head, body) = request.into_parts();
    let body = http_body_util::BodyExt::collect(body).await?.to_bytes();
    let request = http_request(&head, body.to_vec());
    let task = CnCatch(Box::pin(async move {
        let response = handler(&request).await;
        http_response(response)
    }));
    let line = match tokio::task::spawn_local(task).await {
        Ok(Ok(response)) => return Ok(response),
        Ok(Err(line)) => line,
        Err(_) => "canoa: trap: foreign exception".to_string(),
    };
    cn_flush();
    let _ = std::io::stderr().lock().write_all(format!("{line}\n").as_bytes());
    let mut failed = hyper::Response::new(CnHttpBody::from("internal error"));
    *failed.status_mut() = hyper::StatusCode::INTERNAL_SERVER_ERROR;
    let content = hyper::header::HeaderValue::from_static("text/plain; charset=utf-8");
    failed.headers_mut().insert(hyper::header::CONTENT_TYPE, content);
    Ok(failed)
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
        let values = head.headers.get_all(name).iter();
        let values: Vec<_> = values.map(|value| String::from_utf8_lossy(value.as_bytes())).collect();
        entries.push((name.as_str().into(), values.join(", ")));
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

/// A response that cannot be written is a trap in the handler.
fn http_response(response: CnResponse) -> hyper::Response<CnHttpBody> {
    let status = u16::try_from(response.status).ok().filter(|status| (100..600).contains(status));
    let Some(status) = status.and_then(|status| hyper::StatusCode::from_u16(status).ok()) else {
        trap("conversion out of range");
    };
    let mut out = hyper::Response::new(CnHttpBody::from(response.body));
    *out.status_mut() = status;
    for (name, value) in &response.headers.cn_entries {
        let name = hyper::header::HeaderName::from_bytes(name.as_bytes());
        let value = hyper::header::HeaderValue::from_bytes(value.as_bytes());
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
