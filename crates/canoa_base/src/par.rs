use std::sync::atomic::{AtomicUsize, Ordering};

/// The stack of every thread that runs a step: `par_map` workers, and the work thread of each client.
pub const STACK_SIZE: usize = 8 << 20;

/// Runs `f` on every item with at most `threads` threads.
/// The results come back in the order of `items`, so no output depends on thread timing.
pub fn par_map<T: Sync, R: Send>(
    threads: usize,
    items: &[T],
    f: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let workers = threads.min(items.len());
    if workers <= 1 {
        return items.iter().map(f).collect();
    }
    let next = AtomicUsize::new(0);
    let mut results: Vec<Option<R>> = std::iter::repeat_with(|| None).take(items.len()).collect();
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                let work = || {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= items.len() {
                            break done;
                        }
                        done.push((i, f(&items[i])));
                    }
                };
                std::thread::Builder::new()
                    .stack_size(STACK_SIZE)
                    .spawn_scoped(scope, work)
                    .expect("a thread starts")
            })
            .collect();
        for handle in handles {
            let done = handle
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
            for (i, result) in done {
                results[i] = Some(result);
            }
        }
    });
    results
        .into_iter()
        .map(|result| result.expect("every index ran"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_keep_the_order_of_the_items() {
        let items: Vec<u64> = (0..1000).collect();
        let expected: Vec<u64> = items.iter().map(|n| n * n).collect();
        for threads in [0, 1, 2, 8, 2000] {
            assert_eq!(par_map(threads, &items, |n| n * n), expected);
        }
    }

    #[test]
    fn no_items_give_no_results() {
        assert!(par_map(4, &[] as &[u8], |n| *n).is_empty());
    }

    #[test]
    #[should_panic(expected = "a worker panics")]
    fn a_panic_reaches_the_caller() {
        par_map(2, &[1, 2, 3], |n| {
            if *n == 2 {
                panic!("a worker panics")
            } else {
                *n
            }
        });
    }
}
