// The part `async` of the Kotlin runtime (TGT6; execution, section 7.8): the one file that names
// `kotlinx.coroutines`. `project_files` writes it when a module needs it.

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainCoroutineDispatcher
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.yield
import kotlin.coroutines.ContinuationInterceptor
import kotlin.coroutines.cancellation.CancellationException

class CnTask<T> {
    @JvmField var running: Boolean = true
    @JvmField var value: T? = null
    @JvmField var line: String? = null
    @JvmField var waiters: Int = 0
    @JvmField val done: CompletableDeferred<Unit> = CompletableDeferred<Unit>()
}

object CnSup {
    @JvmField var scope: CoroutineScope? = null
    @JvmField var live: Int = 0
    @JvmField var idle: CompletableDeferred<Unit>? = null
}

fun <T> cnSpawn(start: suspend () -> T): CnTask<T> {
    val t = CnTask<T>()
    val scope = CnSup.scope ?: CoroutineScope(SupervisorJob() + Dispatchers.Main).also { CnSup.scope = it }
    CnSup.live += 1
    scope.async(start = CoroutineStart.DEFAULT) {
        try {
            val v = start()
            cnFinish(t, v, null)
        } catch (e: CancellationException) {
            throw e
        } catch (e: VirtualMachineError) {
            cnLimit(e)
        } catch (e: Throwable) {
            cnFinish(t, null, cnTrapLine(e))
        }
    }
    return t
}

fun <T> cnFinish(t: CnTask<T>, v: T?, line: String?) {
    t.value = v
    t.line = line
    t.running = false
    CnSup.live -= 1
    cnLost(t)
    t.done.complete(Unit)
    if (CnSup.live == 0) CnSup.idle?.complete(Unit)
}

/** Writes the trap of `t` when it has no waiter. The log then counts as one, so a trap is written one time. */
fun cnLost(t: CnTask<*>) {
    val line = t.line
    if (line == null || t.waiters > 0) return
    t.waiters = 1
    if (cnCurrentTest != null) cnStop(CnTrap(line))
    cnFlush()
    cnWriteErr(line)
    cnUnobserved = true
}

/** Takes a wait that native code cancelled out of the count of `t`. */
fun cnDrop(t: CnTask<*>) {
    t.waiters -= 1
    cnLost(t)
}

suspend fun <T> cnAwait(t: CnTask<T>): T {
    t.waiters += 1
    try {
        if (t.running) t.done.await()
    } catch (e: CancellationException) {
        cnDrop(t)
        throw e
    }
    val line = t.line
    if (line != null) throw CnTrap(line)
    return t.value as T
}

suspend fun <T> cnAll(ts: MutableList<CnTask<T>>): MutableList<T> {
    for (t in ts) t.waiters += 1
    try {
        for (t in ts) {
            if (t.running) t.done.await()
        }
    } catch (e: CancellationException) {
        for (t in ts) cnDrop(t)
        throw e
    }
    for (t in ts) {
        val line = t.line
        if (line != null) throw CnTrap(line)
    }
    val out = ArrayList<T>(ts.size)
    for (t in ts) out.add(t.value as T)
    return out
}

suspend fun cnWaitAll() {
    while (CnSup.live > 0) {
        val d = CompletableDeferred<Unit>()
        CnSup.idle = d
        d.await()
    }
}

fun cnLimit(e: Throwable): Nothing {
    if (cnUnderMain()) cnStop(e)
    val t = Thread.currentThread()
    t.uncaughtExceptionHandler?.uncaughtException(t, e)
    throw e
}

fun <R> cnRunAsync(body: suspend () -> R): R = runBlocking {
    val sup = SupervisorJob(coroutineContext[Job])
    CnSup.scope = CoroutineScope(coroutineContext + sup)
    val top: CoroutineScope = this
    cnFlushHook = { top.launch { cnFlush() } }
    val r = body()
    cnWaitAll()
    sup.complete()
    sup.join()
    cnFlushHook = null
    r
}

fun cnStartAsync(args: Array<String>, body: suspend () -> Long): Int {
    cnMark(args)
    val status = cnRunAsync {
        try {
            cnStatus(body())
        } catch (e: Throwable) {
            cnStop(e)
        }
    }
    cnFlush()
    return if (cnUnobserved) 70 else status
}

/** `time.sleep`; a wait of 0 or less is still an await (CD-prelude-32). */
suspend fun cnSleep(ms: Long) {
    if (ms <= 0L) yield() else delay(ms)
}

/** The scope of the tasks in a library: the dispatcher of the first caller (execution, section 7.8). */
suspend fun cnLibEnter() {
    if (CnSup.scope != null) return
    val d = currentCoroutineContext()[ContinuationInterceptor]
    val main = d == null || d is MainCoroutineDispatcher || d !is CoroutineDispatcher
    CnSup.scope = CoroutineScope(SupervisorJob() + (if (main) Dispatchers.Main else d as CoroutineDispatcher))
}

class CnTestAsync(name: String, file: String, line: Int, @JvmField val run: suspend () -> Unit) {
    @JvmField val test: CnTest = CnTest(name, file, line) {}
}

fun cnTestRunAsync(args: Array<String>, tests: Array<CnTestAsync>): Int {
    val start = cnTestStart(args, tests.map { it.test.name })
    if (start < 0) return 2
    return cnStartAsync(emptyArray()) {
        for (i in start until tests.size) {
            cnTestBegin(tests[i].test)
            try { tests[i].run() } catch (error: Throwable) { cnStop(error) }
            cnWaitAll()
            cnTestEnd(tests[i].test)
        }
        0L
    }
}
