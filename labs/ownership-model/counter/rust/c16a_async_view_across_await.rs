// C16a. A view of top-level state that lives across an `await` (ASY2: other tasks run there).
// Canoa: let sessions: Map<string, Session> = Map()
//        async fn handle(id: string): string { const s = sessions.get(id)!; await pause(); return s.user }
//        async fn rename(id: string) { sessions.get(id)!.user = "changed" }
// A view of a local across an `await` is fine (first line of output).
// rustc accepts the view of top-level state too. Expect: a panic at run time ("already borrowed").
use std::cell::RefCell;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};

struct Session { user: String }
thread_local! {
    static SESSIONS: &'static RefCell<HashMap<String, Session>> = Box::leak(Box::new(RefCell::new(HashMap::new())));
}
fn sessions() -> &'static RefCell<HashMap<String, Session>> { SESSIONS.with(|s| *s) }

struct Pause(bool);
impl Future for Pause {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<()> {
        if self.0 { Poll::Ready(()) } else { self.0 = true; Poll::Pending }
    }
}

async fn local_view() -> usize {
    let todos = vec!["first".to_string()];
    let first = &todos[0]; // ALIAS of a local: no other task can reach it
    Pause(false).await;
    first.len()
}

async fn handle(id: &str) -> String {
    let guard = sessions().borrow();
    let s = guard.get(id).unwrap(); // ALIAS: no statement of this function changes `sessions`
    Pause(false).await;
    s.user.clone()
}

async fn rename(id: &str) {
    sessions().borrow_mut().get_mut(id).unwrap().user = "changed".to_string();
}

// A current-thread executor: polls every task in turn.
fn run_all(mut tasks: Vec<Pin<Box<dyn Future<Output = ()>>>>) {
    let mut cx = Context::from_waker(Waker::noop());
    while !tasks.is_empty() {
        let mut i = 0;
        while i < tasks.len() {
            if tasks[i].as_mut().poll(&mut cx).is_ready() { let _ = tasks.remove(i); } else { i += 1; }
        }
    }
}

fn main() {
    run_all(vec![Box::pin(async { println!("local view across await: {}", local_view().await); })]);
    sessions().borrow_mut().insert("1".to_string(), Session { user: "ana".to_string() });
    run_all(vec![
        Box::pin(async { println!("{}", handle("1").await); }),
        Box::pin(async { rename("1").await; }),
    ]);
}
