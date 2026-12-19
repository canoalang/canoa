// The part `task` of the runtime: written after `cn_rt.rs` when a module or a project file names one of its items.

// ----- Tasks (ASY1, ASY2, ASY6; `execution.md`, section 7.8) -----

/// The future of an `async` function value.
pub type CnFuture<'a, T> = std::pin::Pin<Box<dyn std::future::Future<Output = T> + 'a>>;

enum CnOutcome<T> {
    Running,
    Value(T),
    Trap(String),
}

struct CnTaskData<T> {
    outcome: RefCell<CnOutcome<T>>,
    waiters: Cell<u32>,
    done: tokio::sync::Notify,
}

/// `Task<T>`: every copy of the handle is the same task.
pub struct CnTask<T>(std::rc::Rc<CnTaskData<T>>);

impl<T> Clone for CnTask<T> {
    fn clone(&self) -> Self {
        CnTask(self.0.clone())
    }
}

thread_local! {
    static LIVE: Cell<u32> = const { Cell::new(0) };
    static ALL: &'static tokio::sync::Notify = Box::leak(Box::new(tokio::sync::Notify::new()));
}

/// The boundary of a task: polls the body inside `catch_unwind`.
struct CnCatch<F: ?Sized>(std::pin::Pin<Box<F>>);

impl<F: std::future::Future + ?Sized> std::future::Future for CnCatch<F> {
    type Output = Result<F::Output, String>;
    fn poll(mut self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> std::task::Poll<Self::Output> {
        let body = self.0.as_mut();
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| body.poll(cx))) {
            Ok(std::task::Poll::Ready(v)) => std::task::Poll::Ready(Ok(v)),
            Ok(std::task::Poll::Pending) => std::task::Poll::Pending,
            Err(p) => std::task::Poll::Ready(Err(trap_line(&*p))),
        }
    }
}

/// `spawn` (execution.md, section 7.8).
pub fn cn_spawn<T: 'static>(body: impl std::future::Future<Output = T> + 'static) -> CnTask<T> {
    let task = CnTask(std::rc::Rc::new(CnTaskData {
        outcome: RefCell::new(CnOutcome::Running),
        waiters: Cell::new(0),
        done: tokio::sync::Notify::new(),
    }));
    LIVE.with(|l| l.set(l.get() + 1));
    let t = task.clone();
    tokio::task::spawn_local(async move {
        let r = CnCatch(Box::pin(body)).await;
        finish(&t, r);
    });
    task
}

fn finish<T>(task: &CnTask<T>, r: Result<T, String>) {
    let unobserved = match r {
        Ok(v) => {
            *task.0.outcome.borrow_mut() = CnOutcome::Value(v);
            None
        }
        Err(line) => {
            let out = if task.0.waiters.get() == 0 { Some(line.clone()) } else { None };
            *task.0.outcome.borrow_mut() = CnOutcome::Trap(line);
            out
        }
    };
    LIVE.with(|l| l.set(l.get() - 1));
    if let Some(line) = unobserved {
        if CN.with(|s| s.test.borrow().is_some()) {
            cn_test_trap(&line);
        }
        cn_flush();
        let mut bytes = line.into_bytes();
        bytes.push(b'\n');
        let _ = std::io::stderr().lock().write_all(&bytes);
        CN.with(|s| s.unobserved.set(true));
    }
    task.0.done.notify_waiters();
    if LIVE.with(|l| l.get()) == 0 {
        ALL.with(|a| a.notify_waiters());
    }
}

/// `await t`: the clone is the one copy of the result (execution.md, section 7.4).
pub async fn cn_await<T: Clone>(task: &CnTask<T>) -> T {
    task.0.waiters.set(task.0.waiters.get() + 1);
    loop {
        let wait = task.0.done.notified();
        match &*task.0.outcome.borrow() {
            CnOutcome::Value(v) => return v.clone(),
            CnOutcome::Trap(line) => std::panic::panic_any(CnTrap { line: line.clone() }),
            CnOutcome::Running => {}
        }
        wait.await;
    }
}

/// `await Task.all(ts)`.
pub async fn cn_all<T: Clone>(tasks: &[CnTask<T>]) -> Vec<T> {
    for t in tasks {
        t.0.waiters.set(t.0.waiters.get() + 1);
    }
    for t in tasks {
        loop {
            let wait = t.0.done.notified();
            if !matches!(&*t.0.outcome.borrow(), CnOutcome::Running) {
                break;
            }
            wait.await;
        }
    }
    let mut out = Vec::with_capacity(tasks.len());
    for t in tasks {
        match &*t.0.outcome.borrow() {
            CnOutcome::Value(v) => out.push(v.clone()),
            CnOutcome::Trap(line) => std::panic::panic_any(CnTrap { line: line.clone() }),
            CnOutcome::Running => {}
        }
    }
    out
}

/// Waits until no spawned task is live.
/// `time.sleep(ms)`; a wait of 0 or less is still an await (CD-prelude-32).
pub async fn sleep(ms: i64) {
    if ms <= 0 {
        return tokio::task::yield_now().await;
    }
    tokio::time::sleep(std::time::Duration::from_millis(ms as u64)).await;
}

pub async fn cn_wait_all() {
    let all: &'static tokio::sync::Notify = ALL.with(|a| *a);
    loop {
        let wait = all.notified();
        if LIVE.with(|l| l.get()) == 0 {
            return;
        }
        wait.await;
    }
}

/// Steps 5 to 12 of the start function of a program that uses async.
pub fn cn_main_async(main: impl std::future::Future<Output = i32> + 'static) -> i32 {
    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .on_thread_park(cn_flush)
        .build_local(tokio::runtime::LocalOptions::default())
    {
        Ok(rt) => rt,
        Err(_) => cn_trap_exit("canoa: trap: foreign exception"),
    };
    let status = rt.block_on(async {
        match CnCatch(Box::pin(main)).await {
            Ok(status) => {
                cn_wait_all().await;
                status
            }
            Err(line) => cn_trap_exit(&line),
        }
    });
    cn_end(status)
}

#[derive(Clone, Copy)]
pub struct CnTestAsync {
    pub name: &'static str,
    pub file: &'static str,
    pub line: u32,
    pub run: fn() -> CnFuture<'static, ()>,
}
pub fn cn_test_run_async(args: impl IntoIterator<Item = std::ffi::OsString>, tests: &[CnTestAsync]) -> i32 {
    let names: Vec<_> = tests.iter().map(|test| test.name).collect();
    let Some(start) = cn_test_start(args, &names) else {
        return 2;
    };
    let tests = tests[start..].to_vec();
    cn_main_async(async move {
        for test in tests {
            cn_test_begin(test.name, test.file, test.line);
            if let Err(line) = CnCatch((test.run)()).await {
                cn_test_trap(&line);
            }
            cn_wait_all().await;
            cn_test_end(test.name);
        }
        0
    })
}
