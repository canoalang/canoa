//! Native protocol transport. The reader remains live while compiler requests run.
use lsp_server::{Connection, Message};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};

/// What the loop waits for, on one channel (section 2.3). A job has its own channel, which each turn without an event
/// reads.
pub(crate) enum Event {
    /// A message of the client.
    Client(Value),
    /// The client closed its side.
    Closed,
    /// A frame of the TypeScript engine of the root package with this key, or its end.
    Engine(String, Option<Vec<u8>>),
    /// No event came for a while.
    Idle,
}

/// The forward thread: it moves each message of the client into the channel of the loop.
pub(crate) fn forward(connection: &Connection, events: Sender<Event>) {
    let messages = connection.receiver.clone();
    std::thread::spawn(move || {
        let sent = |message: Message| events.send(Event::Client(value(&message))).is_ok();
        if messages.into_iter().all(sent) {
            let _ = events.send(Event::Closed);
        }
    });
}

pub fn stdio() -> u8 {
    let (connection, client) = Connection::memory();
    // `Connection::stdio` gives memory for each length that a header names; `read_frame` has a limit.
    let Connection { sender, receiver } = client;
    let reader = std::thread::spawn(move || {
        let mut stdin = std::io::stdin().lock();
        while let Some(text) = canoa_host::read_frame(&mut stdin)? {
            let message = serde_json::from_str::<Message>(&text)?;
            let exit = matches!(&message, Message::Notification(sent) if sent.method == "exit");
            if sender.send(message).is_err() || exit {
                break;
            }
        }
        std::io::Result::Ok(())
    });
    let writer = std::thread::spawn(move || {
        let mut stdout = std::io::stdout().lock();
        receiver.into_iter().try_for_each(|message| {
            canoa_host::write_frame(&mut stdout, value(&message).to_string().as_bytes())
        })
    });
    let code = crate::serve(
        connection,
        crate::ServeOptions {
            idle: crate::Idle::Timer,
        },
    ) as u8;
    if code == 3 {
        return code;
    }
    // The last answers leave also after an error of the reader.
    let ended = [writer, reader].map(|thread| thread.join().expect("the transport does not panic"));
    if let Some(error) = ended.into_iter().find_map(Result::err) {
        canoa_host::lsp_log(&error.to_string());
        return 1;
    }
    code
}
fn value(message: &Message) -> Value {
    let mut value = serde_json::to_value(message).expect("protocol message is serializable");
    value["jsonrpc"] = json!("2.0");
    value
}
fn cancellation(queue: &VecDeque<Event>, id: &Value) -> bool {
    queue.iter().any(|event| matches!(event, Event::Client(input) if input["method"] == "$/cancelRequest" && input["params"]["id"] == *id))
}
pub(crate) fn serve(
    connection: &Connection,
    events: &Receiver<Event>,
    handler: &mut impl FnMut(Event) -> Result<(Vec<Value>, Option<u8>), String>,
    idle: crate::Idle,
) -> Result<u8, String> {
    let mut queue = VecDeque::new();
    loop {
        let event = match queue.pop_front() {
            Some(event) => event,
            None => match events.recv_timeout(std::time::Duration::from_millis(50)) {
                Ok(event) => event,
                Err(RecvTimeoutError::Timeout) => Event::Idle,
                Err(RecvTimeoutError::Disconnected) => Event::Closed,
            },
        };
        let input = match event {
            Event::Client(input) => input,
            Event::Closed => return Ok(1),
            event => {
                let (output, exit) = handler(event)?;
                send(connection, output)?;
                if let Some(exit) = exit {
                    return Ok(exit);
                }
                continue;
            }
        };
        if idle == crate::Idle::Manual && input["method"] == "canoa/batch" {
            if let Some(messages) = input["params"].as_array() {
                for message in messages.iter().rev() {
                    if let Ok(message) = serde_json::from_value::<Message>(message.clone()) {
                        queue.push_front(Event::Client(value(&message)));
                    }
                }
            }
            continue;
        }
        queue.extend(events.try_iter());
        let request = input.get("id").filter(|_| {
            input["method"].as_str().is_some_and(|method| {
                method.starts_with("textDocument/")
                    || matches!(method, "completionItem/resolve" | "workspace/symbol")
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
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                handler(Event::Client(input.clone()))
            })) {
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
            handler(Event::Client(input.clone()))?
        };
        // Requests compute against one immutable snapshot. The reader can queue a
        // cancellation or an edit while that computation is running.
        queue.extend(events.try_iter());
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

#[cfg(test)]
mod tests {
    use super::*;
    /// A loop whose channel already holds these messages.
    fn queue(messages: Vec<Value>) -> Receiver<Event> {
        let (sender, events) = std::sync::mpsc::channel();
        for message in messages {
            sender.send(Event::Client(message)).unwrap();
        }
        events
    }
    fn answer(event: Event) -> Result<(Vec<Value>, Option<u8>), String> {
        let Event::Client(input) = event else {
            return Ok((Vec::new(), None));
        };
        assert_ne!(
            input["method"], "textDocument/hover",
            "test handler failure"
        );
        Ok((
            input
                .get("id")
                .map(|id| vec![json!({"id":id,"result":null})])
                .unwrap_or_default(),
            (input["method"] == "exit").then_some(0),
        ))
    }
    #[test]
    fn queued_cancellation_and_later_changes_preserve_snapshot_order() {
        for cancel in [true, false] {
            let (server, client) = Connection::memory();
            let later = if cancel {
                "$/cancelRequest"
            } else {
                "textDocument/didChange"
            };
            let events = queue(vec![
                json!({"id":1,"method":"textDocument/completion","params":{}}),
                json!({"method":later,"params":{"id":1}}),
                json!({"method":"exit"}),
            ]);
            let code = serve(&server, &events, &mut answer, crate::Idle::Manual);
            assert_eq!(code, Ok(0));
            let reply = value(&client.receiver.recv().unwrap());
            assert_eq!(reply["error"]["code"] == -32800, cancel, "{reply}");
            assert_eq!(reply.get("result").is_some(), !cancel, "{reply}");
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
        let events = queue(vec![
            json!({"id":1,"method":"textDocument/hover"}),
            json!({"id":2,"method":"shutdown"}),
            json!({"method":"exit"}),
        ]);
        let code = serve(&server, &events, &mut answer, crate::Idle::Manual);
        assert_eq!(code, Ok(0));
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
