// C16b. `spawn bump(&count)`: a task that holds an `&` argument of a local outlives the
// statement. Draft 1 has no rule. Expect: error[E0597] (the task must be 'static).
use std::future::Future;
use std::pin::Pin;
async fn bump(n: &mut i64) { *n = *n + 1; }
fn spawn(_task: Pin<Box<dyn Future<Output = ()> + 'static>>) {}
fn main() {
    let mut count: i64 = 0;
    spawn(Box::pin(bump(&mut count)));
    println!("{}", count);
}
