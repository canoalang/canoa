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
    *task.0.outcome.borrow_mut() = match r {
        Ok(v) => CnOutcome::Value(v),
        Err(line) => CnOutcome::Trap(line),
    };
    LIVE.with(|l| l.set(l.get() - 1));
    unobserved(task);
    task.0.done.notify_waiters();
    if LIVE.with(|l| l.get()) == 0 {
        ALL.with(|a| a.notify_waiters());
    }
}

/// Writes the trap of `task` when it has no waiter. The log then counts as one, so a trap is written one time.
fn unobserved<T>(task: &CnTask<T>) {
    let line = match &*task.0.outcome.borrow() {
        CnOutcome::Trap(line) if task.0.waiters.get() == 0 => line.clone(),
        _ => return,
    };
    task.0.waiters.set(1);
    if CN.with(|s| s.test.borrow().is_some()) {
        cn_test_trap(&line);
    }
    cn_flush();
    let mut bytes = line.into_bytes();
    bytes.push(b'\n');
    let _ = std::io::stderr().lock().write_all(&bytes);
    CN.with(|s| s.unobserved.set(true));
}

/// One waiter of each task. Native code can drop the future of a wait: the waiters then leave the count. A wait that
/// gets a trap forgets this value, so the trap stays observed.
struct CnWait<'a, T>(&'a [CnTask<T>]);

impl<'a, T> CnWait<'a, T> {
    fn new(tasks: &'a [CnTask<T>]) -> Self {
        for t in tasks {
            t.0.waiters.set(t.0.waiters.get() + 1);
        }
        CnWait(tasks)
    }
}

impl<T> Drop for CnWait<'_, T> {
    fn drop(&mut self) {
        for t in self.0 {
            t.0.waiters.set(t.0.waiters.get() - 1);
            unobserved(t);
        }
    }
}

/// `await t`: the clone is the one copy of the result (execution.md, section 7.4).
pub async fn cn_await<T: Clone>(task: &CnTask<T>) -> T {
    let waiter = CnWait::new(std::slice::from_ref(task));
    loop {
        let wait = task.0.done.notified();
        match &*task.0.outcome.borrow() {
            CnOutcome::Value(v) => return v.clone(),
            CnOutcome::Trap(line) => {
                std::mem::forget(waiter);
                std::panic::panic_any(CnTrap { line: line.clone() })
            }
            CnOutcome::Running => {}
        }
        wait.await;
    }
}

/// `await Task.all(ts)`.
pub async fn cn_all<T: Clone>(tasks: &[CnTask<T>]) -> Vec<T> {
    let waiter = CnWait::new(tasks);
    for t in tasks {
        loop {
            let wait = t.0.done.notified();
            if !matches!(&*t.0.outcome.borrow(), CnOutcome::Running) {
                break;
            }
            wait.await;
        }
    }
    std::mem::forget(waiter);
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

/// `time.sleep(ms)`; a wait of 0 or less is still an await (CD-prelude-32).
pub async fn sleep(ms: i64) {
    if ms <= 0 {
        GAVE_WAY.set(true);
        return tokio::task::yield_now().await;
    }
    tokio::time::sleep(std::time::Duration::from_millis(ms as u64)).await;
}

/// Waits until no spawned task is live.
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

/// The waker of the main task, with a mark. tokio tells nobody that something on this thread woke the main task.
struct CnMain {
    waker: std::task::Waker,
    woken: std::sync::atomic::AtomicBool,
}

impl std::task::Wake for CnMain {
    fn wake(self: std::sync::Arc<Self>) {
        self.wake_by_ref();
    }
    fn wake_by_ref(self: &std::sync::Arc<Self>) {
        self.woken.swap(true, std::sync::atomic::Ordering::Release);
        self.waker.wake_by_ref();
    }
}

thread_local! {
    static MAIN: RefCell<Option<std::sync::Arc<CnMain>>> = const { RefCell::new(None) };
    /// A task gave its turn away with `sleep(0)`.
    static GAVE_WAY: Cell<bool> = const { Cell::new(false) };
}

/// Whether the main task waits for its turn: something woke it, it gave its turn away with `sleep(0)`, or it used up the
/// budget that tokio gives a task for one turn. A host that works while the runtime waits, for example a driver of
/// sockets, asks this to know when it has to give the thread back. Rust text gives the turn of the main task away with
/// `sleep(0)`: nobody sees a `tokio::task::yield_now()` of its own.
pub fn cn_main_is_woken() -> bool {
    MAIN.with_borrow(|main| main.as_ref().is_some_and(|main| main.woken.load(std::sync::atomic::Ordering::Acquire)))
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
    let mut main = std::pin::pin!(async {
        match CnCatch(Box::pin(main)).await {
            Ok(status) => {
                cn_wait_all().await;
                status
            }
            Err(line) => cn_trap_exit(&line),
        }
    });
    let mut own = None;
    let status = rt.block_on(std::future::poll_fn(|cx| {
        let own = own.get_or_insert_with(|| {
            let own = std::sync::Arc::new(CnMain { waker: cx.waker().clone(), woken: Default::default() });
            MAIN.set(Some(own.clone()));
            own
        });
        // As tokio does it: a wake from another thread is either in the mark or in what this poll reads.
        own.woken.swap(false, std::sync::atomic::Ordering::AcqRel);
        GAVE_WAY.set(false);
        let poll = main.as_mut().poll(&mut std::task::Context::from_waker(&own.clone().into()));
        // tokio wakes a task that gave way only after the others had their turn, and a host asks before that.
        if poll.is_pending() && (GAVE_WAY.get() || !tokio::task::coop::has_budget_remaining()) {
            std::task::Wake::wake_by_ref(own);
        }
        poll
    }));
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
