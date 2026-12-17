//! Native protocol transport. The reader remains live while compiler requests run.
use lsp_server::{Connection, Message};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io::BufRead;

pub fn stdio() -> u8 {
    let (connection, threads) = Connection::stdio();
    let code = crate::serve(
        connection,
        crate::ServeOptions {
            idle: crate::Idle::Timer,
        },
    ) as u8;
    if code == 3 {
        return code;
    }
    if let Err(error) = threads.join() {
        canoa_host::lsp_log(&error.to_string());
        1
    } else {
        code
    }
}
fn value(message: &Message) -> Value {
    let mut value = serde_json::to_value(message).expect("protocol message is serializable");
    value["jsonrpc"] = json!("2.0");
    value
}
fn cancellation(queue: &VecDeque<Message>, id: &Value) -> bool {
    queue.iter().any(|message|matches!(message,Message::Notification(n) if n.method=="$/cancelRequest" && n.params["id"]==*id))
}
pub(crate) fn serve(
    connection: &Connection,
    handler: &mut impl FnMut(Value) -> Result<(Vec<Value>, Option<u8>), String>,
    idle: crate::Idle,
) -> Result<u8, String> {
    let mut queue = VecDeque::new();
    loop {
        let message = match queue.pop_front() {
            Some(message) => message,
            None => match connection
                .receiver
                .recv_timeout(std::time::Duration::from_millis(50))
            {
                Ok(message) => message,
                Err(error) if error.is_timeout() => {
                    let (output, exit) = handler(Value::Null)?;
                    send(connection, output)?;
                    if let Some(exit) = exit {
                        return Ok(exit);
                    }
                    continue;
                }
                Err(_) => return Ok(1),
            },
        };
        if idle == crate::Idle::Manual
            && let Message::Notification(notification) = &message
            && notification.method == "canoa/batch"
        {
            if let Some(messages) = notification.params.as_array() {
                for value in messages.iter().rev() {
                    if let Ok(message) = serde_json::from_value::<Message>(value.clone()) {
                        queue.push_front(message);
                    }
                }
            }
            continue;
        }
        queue.extend(connection.receiver.try_iter());
        let input = value(&message);
        let request = input.get("id").filter(|_| {
            input["method"].as_str().is_some_and(|method| {
                method.starts_with("textDocument/") || method == "completionItem/resolve"
            })
        });
        let (mut output, exit) = if request.is_some_and(|id| cancellation(&queue, id)) {
            (
                vec![
                    json!({"jsonrpc":"2.0","id":input["id"],"error":{"code":-32800,"message":"Request cancelled"}}),
                ],
                None,
            )
        } else if input.get("id").is_some() && input.get("method").is_some() {
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handler(input.clone())))
            {
                Ok(result) => result?,
                Err(panic) => {
                    let message = crate::panic_message(panic.as_ref());
                    canoa_host::lsp_log(&message);
                    (
                        vec![
                            json!({"jsonrpc":"2.0","id":input["id"],"error":{"code":-32603,"message":message}}),
                        ],
                        None,
                    )
                }
            }
        } else {
            handler(input.clone())?
        };
        // Requests compute against one immutable snapshot. The reader can queue a
        // cancellation or an edit while that computation is running.
        queue.extend(connection.receiver.try_iter());
        if let Some(id) = request
            && cancellation(&queue, id)
        {
            let (code, message) = (-32800, "Request cancelled");
            for response in &mut output {
                if response.get("id") == Some(id) {
                    *response =
                        json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}});
                }
            }
        }
        send(connection, output)?;
        if let Some(code) = exit {
            return Ok(code);
        }
    }
}

fn send(connection: &Connection, output: Vec<Value>) -> Result<(), String> {
    for value in output {
        let message: Message = serde_json::from_value(value).map_err(|error| error.to_string())?;
        connection
            .sender
            .send(message)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// Bounded frames for the synchronous build service, including recoverable bad JSON.
pub(crate) fn read_frame(reader: &mut dyn std::io::BufRead) -> std::io::Result<Option<String>> {
    use std::io::{Error, ErrorKind, Read};
    let mut length = None;
    let mut header = 0;
    let mut line = String::new();
    loop {
        line.clear();
        let count = (&mut *reader).take(8193).read_line(&mut line)?;
        if count == 0 {
            return if header == 0 {
                Ok(None)
            } else {
                Err(Error::new(
                    ErrorKind::UnexpectedEof,
                    "Truncated frame header",
                ))
            };
        }
        header += count;
        if header > 8192 {
            return Err(Error::new(ErrorKind::InvalidData, "Frame header too large"));
        }
        if line == "\r\n" {
            break;
        }
        let Some((name, value)) = line.trim_end_matches("\r\n").split_once(':') else {
            return Err(Error::new(ErrorKind::InvalidData, "Invalid frame header"));
        };
        if name.eq_ignore_ascii_case("Content-Length") {
            if length.is_some() {
                return Err(Error::new(
                    ErrorKind::InvalidData,
                    "Duplicate Content-Length",
                ));
            }
            length = Some(
                value
                    .trim()
                    .parse::<usize>()
                    .map_err(|_| Error::new(ErrorKind::InvalidData, "Invalid Content-Length"))?,
            );
        }
    }
    let length = length
        .filter(|length| *length <= 16 * 1024 * 1024)
        .ok_or_else(|| {
            Error::new(
                ErrorKind::InvalidData,
                "Missing or oversized Content-Length",
            )
        })?;
    let mut bytes = vec![0; length];
    reader.read_exact(&mut bytes)?;
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|error| Error::new(ErrorKind::InvalidData, error))
}
pub(crate) fn write_frame(writer: &mut dyn std::io::Write, message: &Value) -> std::io::Result<()> {
    let body = message.to_string();
    write!(writer, "Content-Length: {}\r\n\r\n{}", body.len(), body)?;
    writer.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use lsp_server::{Notification, Request};
    #[test]
    fn queued_cancellation_and_later_changes_preserve_snapshot_order() {
        for cancel in [true, false] {
            let (server, client) = Connection::memory();
            client
                .sender
                .send(Request::new(1.into(), "textDocument/completion".into(), json!({})).into())
                .unwrap();
            client
                .sender
                .send(
                    Notification::new(
                        if cancel {
                            "$/cancelRequest"
                        } else {
                            "textDocument/didChange"
                        }
                        .into(),
                        json!({"id":1}),
                    )
                    .into(),
                )
                .unwrap();
            client
                .sender
                .send(Notification::new("exit".into(), json!({})).into())
                .unwrap();
            assert_eq!(
                serve(
                    &server,
                    &mut |input| Ok((
                        if input.get("id").is_some() {
                            vec![json!({"id":input["id"],"result":[]})]
                        } else {
                            vec![]
                        },
                        (input["method"] == "exit").then_some(0)
                    )),
                    crate::Idle::Manual
                )
                .unwrap(),
                0
            );
            let reply = value(&client.receiver.recv().unwrap());
            if cancel {
                assert_eq!(reply["error"]["code"], -32800);
            } else {
                assert_eq!(reply["result"], json!([]));
            }
        }
    }
    #[test]
    fn public_manual_loop_accepts_batches_and_ignores_unknown_notifications() {
        let (server, client) = Connection::memory();
        for message in [
            json!({"id":1,"method":"initialize","params":{"capabilities":{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true}}}}}),
            json!({"method":"initialized"}),
            json!({"method":"canoa/batch","params":[{"id":2,"method":"textDocument/completion","params":{"textDocument":{"uri":"file:///missing.cn"},"position":{"line":0,"character":0}}},{"method":"$/cancelRequest","params":{"id":2}},{"method":"textDocument/unknown","params":{"textDocument":{"uri":"file:///missing.cn"}}}]}),
            json!({"method":"canoa/idle"}),
            json!({"id":3,"method":"unknown"}),
            json!({"id":4,"method":"shutdown"}),
            json!({"id":5,"method":"unknown"}),
            json!({"method":"exit"}),
        ] {
            client
                .sender
                .send(serde_json::from_value(message).unwrap())
                .unwrap();
        }
        assert_eq!(
            crate::serve(
                server,
                crate::ServeOptions {
                    idle: crate::Idle::Manual
                }
            ),
            0
        );
        let replies: Vec<_> = client
            .receiver
            .try_iter()
            .map(|message| value(&message))
            .collect();
        assert_eq!(replies.len(), 6, "{replies:?}");
        assert!(
            replies
                .iter()
                .any(|reply| reply["method"] == "client/registerCapability")
        );
        for (id, code) in [(2, -32800), (3, -32601), (5, -32600)] {
            assert!(
                replies
                    .iter()
                    .any(|reply| reply["id"] == id && reply["error"]["code"] == code),
                "{replies:?}"
            );
        }
    }
    #[test]
    fn a_request_panic_returns_internal_error_and_the_loop_continues() {
        let (server, client) = Connection::memory();
        for message in [
            json!({"id":1,"method":"textDocument/hover"}),
            json!({"id":2,"method":"shutdown"}),
            json!({"method":"exit"}),
        ] {
            client
                .sender
                .send(serde_json::from_value(message).unwrap())
                .unwrap();
        }
        let code = serve(
            &server,
            &mut |input| {
                assert_ne!(input["id"], 1, "test handler failure");
                Ok((
                    input
                        .get("id")
                        .map(|id| vec![json!({"id":id,"result":null})])
                        .unwrap_or_default(),
                    (input["method"] == "exit").then_some(0),
                ))
            },
            crate::Idle::Manual,
        )
        .unwrap();
        assert_eq!(code, 0);
        let first = value(&client.receiver.recv().unwrap());
        assert_eq!(first["error"]["code"], -32603);
        assert!(
            first["error"]["message"]
                .as_str()
                .unwrap()
                .contains("test handler failure")
        );
        assert_eq!(value(&client.receiver.recv().unwrap())["id"], 2);
    }
}
