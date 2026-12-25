// The TypeScript runtime of Canoa (TGT6), the part that M1 needs. `canoa_emit_ts::project_files` embeds this
// file with `include_str!` and writes it after the header line of PRJ6 as `cn_rt.ts`, the one runtime module of
// the build unit. Erasable syntax only; it compiles under the settings of TEST3 and needs no `@types/node`: it
// reaches Node 24 and Bun 1.4 through the small types below. In a browser, where `process` does not exist,
// `print` and the trap line use the console (`language/execution.md`, section 3.7).
const cn_process = globalThis.process;
/**
 * On Bun `node:fs` takes 3.5 MB of memory, and `node:tty` 2.4 MB. There `console.log` of one text writes the text and
 * a line feed before it returns, waits for a full pipe, and ignores an error, so `print` needs neither module.
 */
const cn_bun = "Bun" in globalThis;
let cn_fsModule;
function cn_fs() {
    return (cn_fsModule ??= cn_process.getBuiltinModule("node:fs"));
}
/** Standard output is a terminal. Only a character device can be one, so most programs never load `node:tty`. */
function cn_isTerminal(p) {
    try {
        if (cn_bun)
            return p.binding("tty_wrap").isTTY(1);
        if (!cn_fs().fstatSync(1).isCharacterDevice())
            return false;
    }
    catch {
        // The host gives no state of this descriptor, or has no such binding; `isatty` decides.
    }
    return p.getBuiltinModule("node:tty").isatty(1);
}
/** The server retry buffer; a non-isolated browser does not expose `SharedArrayBuffer`. */
let cn_sleeper;
/** Writes every byte to the file descriptor; waits 1 ms after `EAGAIN`; ignores any other error (STR7). */
function cn_write(fd, bytes) {
    const fs = cn_fs();
    for (let at = 0; at < bytes.length;) {
        try {
            at += fs.writeSync(fd, bytes, at);
        }
        catch (e) {
            if (e?.code !== "EAGAIN")
                return;
            Atomics.wait((cn_sleeper ??= new Int32Array(new SharedArrayBuffer(4))), 0, 0, 1);
        }
    }
}
// ----- Text (`language/numbers-and-text.md`, sections 8.5, 11.6 and 13.2) -----
const cn_encoder = new TextEncoder();
let cn_flat = 0;
/** UTF-8 bytes of `s`. The read of one character flattens a string built with `+=` (STR4); `cn_flat` keeps it. */
export function cn_utf8Encode(s) {
    cn_flat ^= s.charCodeAt(0);
    return cn_encoder.encode(s);
}
const cn_decoder = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });
/** The text whose UTF-8 encoding is `b`, with its byte order mark (numbers-and-text, section 12). */
export function cn_utf8Decode(b) {
    try {
        return cn_decoder.decode(b);
    }
    catch {
        return undefined;
    }
}
export function cn_bytesEq(a, b) {
    if (a.length !== b.length)
        return false;
    for (let i = 0; i < a.length; i++)
        if (a[i] !== b[i])
            return false;
    return true;
}
/** The order of strings by scalars (STR5): -1, 0 or 1. */
export function cn_strCompare(a, b) {
    if (a === b)
        return 0;
    const n = Math.min(a.length, b.length);
    let i = 0;
    while (i < n && a.charCodeAt(i) === b.charCodeAt(i))
        i++;
    if (i === n)
        return a.length < b.length ? -1 : a.length > b.length ? 1 : 0;
    let x = a.charCodeAt(i);
    let y = b.charCodeAt(i);
    if (x >= 0xd800 && y >= 0xd800) {
        x = x < 0xe000 ? x + 0x2000 : x - 0x800;
        y = y < 0xe000 ? y + 0x2000 : y - 0x800;
    }
    return x < y ? -1 : 1;
}
// ----- `print` and the flush (`language/execution.md`, section 3.7) -----
const CN_BUFFER = 65536;
const cn_buffer = new Uint8Array(cn_bun ? 0 : CN_BUFFER);
let cn_used = 0;
/** The lines that `print` holds on Bun. A UTF-16 unit takes at most 3 bytes, so 21,845 units fit the bound of the buffer. */
let cn_held = "";
/** Set by the start function (section 3.6, step 1): only then does `print` keep bytes in the buffer. */
let cn_underMain = false;
/** Standard output is a terminal: each `print` is written at once (flush point 5). */
let cn_tty = false;
/** `print(x)` with the text of `x`: the text and one line feed, as UTF-8. */
export function cn_print(text) {
    if (cn_process === undefined) {
        console.log(text);
        return;
    }
    if (cn_bun)
        return cn_bunPrint(text);
    const bytes = cn_utf8Encode(text + "\n");
    if (!cn_underMain || cn_tty) {
        cn_write(1, bytes);
        return;
    }
    if (cn_used + bytes.length > CN_BUFFER)
        cn_flush();
    if (bytes.length > CN_BUFFER) {
        cn_write(1, bytes);
        return;
    }
    if (cn_used === 0)
        queueMicrotask(cn_flush);
    cn_buffer.set(bytes, cn_used);
    cn_used += bytes.length;
}
function cn_bunPrint(text) {
    if (cn_held.length + text.length >= 21845)
        cn_flush();
    if (!cn_underMain || cn_tty || text.length >= 21845) {
        console.log(text);
        return;
    }
    if (cn_held === "")
        queueMicrotask(cn_flush);
    cn_held += text + "\n";
}
/** Writes the bytes that `print` holds. */
export function cn_flush() {
    if (cn_held !== "") {
        const text = cn_held.slice(0, -1);
        cn_held = "";
        console.log(text);
    }
    if (cn_used === 0)
        return;
    const n = cn_used;
    cn_used = 0;
    cn_write(1, cn_buffer.subarray(0, n));
}
// ----- Traps (ERR2, ERR3; `language/execution.md`, section 5) -----
const CN_MARK = Symbol.for("canoa.trap");
/** Checked unwrap of an optional (ERR2). */
export function cn_unwrap(value) {
    if (value == null)
        cn_trap("null value");
    return value;
}
/** The test of `f!` on a foreign value (FFI5a). */
export function cn_trapNull() {
    return cn_trap("null value");
}
export function cn_known(cn_v) {
    return cn_v;
}
/** Raises the trap with the line `canoa: trap: <text>`: an `Error` marked with `Symbol.for("canoa.trap")`. */
export function cn_trap(text) {
    throw Object.assign(new Error("canoa: trap: " + text), { [CN_MARK]: true });
}
/** Whether `e` is a trap (section 5.8). */
export function cn_isTrap(e) {
    return typeof e === "object" && e !== null && e[CN_MARK] === true;
}
const CN_LIMITS = [
    "Invalid string length",
    "Invalid array length",
    "Map maximum size exceeded",
    "Set maximum size exceeded",
    "Array buffer allocation failed",
    "Out of memory",
];
/** Whether `e` is a limit of the engine (G10, point 8): never a trap (section 5.6). */
export function cn_isLimit(e) {
    if (!(e instanceof Error))
        return false;
    if (e.name === "InternalError")
        return e.message === "too much recursion";
    return e.name === "RangeError" && (e.message.startsWith("Maximum call stack size exceeded") || CN_LIMITS.includes(e.message));
}
/** Converts a foreign exception at a native entry, preserving traps and limits. */
export function cn_entry(run) {
    try {
        return run();
    }
    catch (error) {
        if (cn_isTrap(error) || cn_isLimit(error))
            throw error;
        return cn_trap("foreign exception");
    }
}
/** `cn_entry` for a `public async fn`. */
export async function cn_entryAsync(run) {
    try {
        return await run();
    }
    catch (error) {
        return cn_entry(() => { throw error; });
    }
}
export function cn_overflowTrap() {
    return cn_trap("integer overflow");
}
export function cn_divTrap() {
    return cn_trap("division by zero");
}
export function cn_convTrap() {
    return cn_trap("conversion out of range");
}
export function cn_charTrap() {
    return cn_trap("invalid char");
}
export function cn_argTrap() {
    return cn_trap("invalid argument");
}
export function cn_indexTrap() {
    return cn_trap("index out of range");
}
// spec gap: no chapter spells `assert` in TypeScript; the runtime function keeps the order of evaluation of a call.
/** `assert(condition, message)` outside a `test` block: the trap `assertion failed`; the message is not written (MOD4). */
export function cn_assert(condition, _message) {
    if (!condition)
        cn_trap("assertion failed");
}
// ----- Numbers (`language/numbers-and-text.md`, section 6.1) -----
const CN_MAX = 9007199254740991;
/** The `Checked` product of section 6.1. */
function cn_mul(a, b) {
    const t = Math.imul(a, b);
    const p = a * b;
    if (t === p)
        return t;
    if (p > CN_MAX || p < -CN_MAX)
        cn_overflowTrap();
    return p;
}
/** NUM5 requires the entire decimal text. Normalize negative zero to the one integer zero. */
export function cn_parseInt(text) {
    const length = text.length;
    if (cn_bun) {
        // There a part of `split` is a view of the text, which `charCodeAt` copies and `parseInt` reads in place. `parseInt`
        // also takes white space, a `+` and a tail: the text is the number alone when its length is that of the digits.
        const n = parseInt(text, 10);
        if (!Number.isSafeInteger(n))
            return undefined;
        let digits = n < 0 ? 2 : 1;
        for (let p = 10; p <= Math.abs(n); p *= 10)
            digits++;
        if (digits === length)
            return n;
        // With zeros in front: after a `1`, the value shows how many digits `parseInt` took. The scan decides a text with a `-`.
        if (length <= 15 && n >= 0 && !Object.is(n, -0))
            return parseInt("1" + text, 10) === 10 ** length + n ? n : undefined;
    }
    const start = text.charCodeAt(0) === 45 ? 1 : 0;
    if (start === length)
        return undefined;
    let n = 0;
    for (let i = start; i < length; i++) {
        const digit = text.charCodeAt(i);
        if (digit < 48 || digit > 57)
            return undefined;
        n = n * 10 + (digit - 48);
    }
    // Each step is exact up to 15 digits.
    if (length - start > 15)
        n = Number(text);
    else if (start === 1)
        n = 0 - n;
    return Number.isSafeInteger(n) ? n + 0 : undefined;
}
/** The decimal texts and the three names of NUM5; `Number` accepts more. */
export function cn_parseFloat(text) {
    return /^(?:-?(?:[0-9]+(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?|Infinity)|NaN)$/.test(text) ? Number(text) : undefined;
}
/** `x.toFixed(d)` (NUM6): a trap where the native function throws. */
export function cn_toFixed(x, d) {
    if (d < 0 || d > 100)
        cn_trap("invalid argument");
    return x.toFixed(d);
}
export function cn_charFrom(n) {
    if (n < 0 || n > 1114111 || (n >= 55296 && n <= 57343))
        cn_charTrap();
    return n;
}
/** `a ** b` on two `int`: exact; traps for a negative exponent and when the result leaves the range. */
export function cn_intPow(a, b) {
    if (b < 0)
        cn_trap("negative exponent");
    let r = 1;
    let base = a;
    let e = b;
    while (e > 0) {
        if (e % 2 === 1)
            r = cn_mul(r, base);
        e = Math.trunc(e / 2);
        if (e > 0)
            base = cn_mul(base, base);
    }
    return r;
}
// ----- The start function (MOD3; `language/execution.md`, section 3.6) -----
/** The line for an error that reaches the start function: the trap line, or the native text of a limit (section 5.6). */
function cn_line(e) {
    if (cn_isLimit(e))
        return String(e);
    return cn_isTrap(e) ? e.message : "canoa: trap: foreign exception";
}
/** Step 7 of section 3.6 on a server platform: flush, the line to standard error, status 70. */
function cn_fail(e) {
    cn_flush();
    cn_write(2, cn_utf8Encode(cn_line(e) + "\n"));
    return cn_process.exit(70);
}
export let cn_mainDone = false;
export let cn_unobserved = false;
let cn_live = 0;
let cn_timer;
function cn_noop() { }
/** Keeps a server process alive while a task is live (section 3.8). */
function cn_arm() {
    if (cn_process !== undefined && cn_timer === undefined)
        cn_timer = setInterval(cn_noop, 2147483647);
}
function cn_disarm() {
    if (cn_timer === undefined)
        return;
    clearInterval(cn_timer);
    cn_timer = undefined;
}
export function cn_start(keepAlive) {
    cn_underMain = true;
    const p = cn_process;
    if (p !== undefined) {
        cn_tty = cn_isTerminal(p);
        p.on("exit", cn_flush);
        p.on("uncaughtException", cn_mainTrap);
        p.on("unhandledRejection", cn_mainTrap);
        if (keepAlive)
            cn_arm();
    }
}
export function cn_args() {
    if (!cn_underMain || cn_testing || cn_process === undefined)
        return [];
    const args = cn_process.argv.slice(2);
    for (let i = 0; i < args.length; i++)
        args[i] = args[i].toWellFormed();
    return args;
}
export function cn_end(status) {
    if (status < 0 || status > 255)
        cn_convTrap();
    cn_mainDone = true;
    if (cn_process !== undefined)
        cn_process.exitCode = cn_unobserved ? 70 : status;
    if (cn_live === 0)
        cn_disarm();
}
/** `process.exit(code)`. */
export function cn_exit(code) {
    if (code < 0 || code > 255)
        cn_convTrap();
    cn_flush();
    return cn_process.exit(code);
}
export function cn_mainTrap(e) {
    if (cn_currentTest !== undefined)
        cn_testTrap(e);
    if (cn_process !== undefined)
        cn_fail(e);
    if (cn_isLimit(e))
        throw e;
    console.error(cn_line(e));
}
let cn_idle = [];
export function cn_spawn(start) {
    cn_live += 1;
    if (cn_underMain)
        cn_arm();
    const t = { p: Promise.resolve().then(start), waiters: 0 };
    t.p.then(() => cn_finish(t, false, undefined), (e) => cn_finish(t, true, e));
    return t;
}
function cn_finish(t, failed, e) {
    cn_live -= 1;
    if (failed && t.waiters === 0)
        cn_lost(e);
    if (cn_live !== 0)
        return;
    const idle = cn_idle;
    cn_idle = [];
    for (const f of idle)
        f();
    if (cn_mainDone)
        cn_disarm();
}
function cn_lost(e) {
    if (cn_process === undefined || cn_currentTest !== undefined || cn_isLimit(e))
        return cn_mainTrap(e);
    cn_flush();
    cn_write(2, cn_utf8Encode(cn_line(e) + "\n"));
    cn_unobserved = true;
    if (cn_underMain)
        cn_process.exitCode = 70;
}
export function cn_await(t) {
    t.waiters += 1;
    return t.p;
}
export async function cn_all(ts) {
    for (const t of ts)
        t.waiters += 1;
    const results = await Promise.allSettled(ts.map((t) => t.p));
    const values = [];
    for (const r of results) {
        if (r.status === "rejected")
            throw r.reason;
        values.push(r.value);
    }
    return values;
}
export function cn_waitAll() {
    return cn_live === 0 ? Promise.resolve() : new Promise((resolve) => { cn_idle.push(() => resolve()); });
}
/** `time.sleep`: `ms <= 0` still waits for one timer turn, and a long wait runs in steps (CD-prelude-32). */
export function cn_sleep(ms) {
    return new Promise((resolve) => { cn_timeout(resolve, cn_monotonic() + ms); });
}
/** A timer can end a fraction of a millisecond early on the clock of `monotonic`, so the end is tested. */
function cn_timeout(done, end) {
    const left = Math.min(Math.max(Math.ceil(end - cn_monotonic()), 0), 2147483647);
    setTimeout(() => (cn_monotonic() < end ? cn_timeout(done, end) : done()), left);
}
export function cn_monotonic() {
    return performance.now();
}
/** `env.get(name)`; Deno refuses a value that is not valid text (CD-prelude-33). */
export function cn_envGet(name) {
    if (name === "" || name.includes("=") || name.includes("\u0000"))
        return undefined;
    let v;
    try {
        v = cn_process.env[name];
    }
    catch (e) {
        if (e instanceof Error && e.name === "InvalidData")
            return undefined;
        throw e;
    }
    return typeof v === "string" ? v.toWellFormed() : undefined;
}
/** `html.escape(text)`; the input itself when nothing changes (CD-prelude-35). */
export function cn_htmlEscape(s) {
    let out = "";
    let from = 0;
    for (let at = 0; at < s.length; at += 1) {
        const entity = cn_entity(s.charCodeAt(at));
        if (entity === undefined)
            continue;
        out += s.slice(from, at) + entity;
        from = at + 1;
    }
    return from === 0 ? s : out + s.slice(from);
}
function cn_entity(unit) {
    switch (unit) {
        case 34: return "&quot;";
        case 38: return "&amp;";
        case 39: return "&#39;";
        case 60: return "&lt;";
        case 62: return "&gt;";
        default: return undefined;
    }
}
export function cn_unreachable() {
    throw new Error("canoa: unreachable");
}
export function cn_strCount(s) {
    if (!cn_surrogate.test(s))
        return s.length;
    let n = s.length;
    for (let i = 0; i < s.length; i++)
        if ((s.charCodeAt(i) & 0xfc00) === 0xdc00)
            n--;
    return n;
}
// The methods of `string` by scalars (STR2, STR3; numbers-and-text, sections 9 and 10). A text with no
// surrogate has one unit for each scalar, so unit positions serve.
const cn_surrogate = /[\uD800-\uDFFF]/;
/** The unit position of the scalar position `p >= 0`, at most the length. */
function cn_unit(s, p) {
    let i = 0;
    for (; p > 0 && i < s.length; p--)
        i += s.codePointAt(i) > 0xffff ? 2 : 1;
    return i;
}
export function cn_strChars(s) {
    return Array.from(s, (c) => c.codePointAt(0));
}
export function cn_joinChars(xs, separator) {
    return xs.map((c) => String.fromCodePoint(c)).join(separator);
}
export function cn_strAt(s, i) {
    if (i < 0) {
        if (cn_surrogate.test(s))
            i += cn_strCount(s);
        else
            i += s.length;
        if (i < 0)
            return undefined;
    }
    return s.codePointAt(cn_unit(s, i));
}
export function cn_strSlice(s, a, b = CN_MAX) {
    // Only the text before the end of the slice decides, so a short slice of a long text is quick.
    if (!cn_surrogate.test(a < 0 || b < 0 ? s : s.slice(0, b)))
        return s.slice(a, b);
    const n = a < 0 || b < 0 ? cn_strCount(s) : 0;
    const from = a < 0 ? Math.max(n + a, 0) : a;
    const to = b < 0 ? Math.max(n + b, 0) : b;
    return from >= to ? "" : s.slice(cn_unit(s, from), cn_unit(s, to));
}
/** A unit position of a match as a scalar position. */
function cn_scalar(s, p) {
    if (p < 0)
        return undefined;
    return cn_surrogate.test(s) ? cn_strCount(s.slice(0, p)) : p;
}
export function cn_strIndexOf(s, t) {
    return cn_scalar(s, s.indexOf(t));
}
export function cn_strLastIndexOf(s, t) {
    return cn_scalar(s, s.lastIndexOf(t));
}
export function cn_strBefore(s, t) {
    const p = s.indexOf(t);
    return p < 0 ? undefined : s.slice(0, p);
}
export function cn_strAfter(s, t) {
    const p = s.indexOf(t);
    return p < 0 ? undefined : s.slice(p + t.length);
}
export function cn_strBeforeLast(s, t) {
    const p = s.lastIndexOf(t);
    return p < 0 ? undefined : s.slice(0, p);
}
export function cn_strAfterLast(s, t) {
    const p = s.lastIndexOf(t);
    return p < 0 ? undefined : s.slice(p + t.length);
}
export function cn_strStripPrefix(s, t) {
    return s.startsWith(t) ? s.slice(t.length) : undefined;
}
export function cn_strStripSuffix(s, t) {
    return s.endsWith(t) ? s.slice(0, s.length - t.length) : undefined;
}
export function cn_strSplitOnce(s, t) {
    const p = s.indexOf(t);
    return p < 0 ? undefined : [s.slice(0, p), s.slice(p + t.length)];
}
export function cn_strSplit(s, t) {
    if (t === "")
        cn_trap("invalid argument");
    return s.split(t);
}
export function cn_strLines(s) {
    const parts = s.split("\n");
    const last = parts.pop();
    const lines = parts.map((part) => (part.endsWith("\r") ? part.slice(0, -1) : part));
    if (last !== "")
        lines.push(last);
    return lines;
}
export function cn_strReplaceAll(s, t, r) {
    if (t !== "")
        return s.replaceAll(t, r);
    let out = "";
    let p = 0;
    for (const c of [...s, ""]) {
        out += r.replace(/\$([$&`'])/g, (_all, kind) => kind === "$" ? "$" : kind === "`" ? s.slice(0, p) : kind === "'" ? s.slice(p) : "");
        out += c;
        p += c.length;
    }
    return out;
}
/** The scalars that fill `s` up to `n`. */
function cn_fill(s, n, f) {
    const m = n - cn_strCount(s);
    if (m <= 0 || f === "")
        return "";
    if (!cn_surrogate.test(f))
        return f.repeat(Math.ceil(m / f.length)).slice(0, m);
    const scalars = [...f];
    return f.repeat(Math.trunc(m / scalars.length)) + scalars.slice(0, m % scalars.length).join("");
}
export function cn_strPadStart(s, n, f) {
    return cn_fill(s, n, f) + s;
}
export function cn_strPadEnd(s, n, f) {
    return s + cn_fill(s, n, f);
}
export function cn_strRepeat(s, n) {
    if (n < 0)
        cn_trap("invalid argument");
    return s === "" ? "" : s.repeat(n);
}
// Array growth (TYP5; targets/typescript.md, section 7.12).
export function cn_sizeLimit() {
    const error = new RangeError("Invalid array length");
    if (cn_underMain && cn_process !== undefined)
        cn_fail(error);
    throw error;
}
export function cn_sized(xs) {
    if (xs.length > 2147483647)
        cn_sizeLimit();
    return xs;
}
/** A spread argument must not use the host's argument stack or mutate before the size test. */
export function cn_pushAll(xs, items) {
    const count = items.length;
    if (xs.length + count > 2147483647)
        cn_sizeLimit();
    for (let index = 0; index < count; index++)
        xs.push(items[index]);
}
export function cn_swap(xs, i, j) {
    if (i < 0 || j < 0 || i >= xs.length || j >= xs.length)
        cn_indexTrap();
    const old = xs[i];
    xs[i] = xs[j];
    xs[j] = old;
}
export function cn_sort(xs, order) {
    const boxes = xs.map((value) => ({ value }));
    boxes.sort((a, b) => order(a.value, b.value));
    for (let i = 0; i < boxes.length; ++i)
        xs[i] = boxes[i].value;
}
export function cn_spliceAll(xs, start, deleteCount, items) {
    const length = xs.length;
    const position = start < 0 ? Math.max(0, length + start) : Math.min(start, length);
    const removedCount = Math.min(Math.max(deleteCount, 0), length - position);
    const count = items.length;
    const size = length - removedCount + count;
    if (size > 2147483647)
        cn_sizeLimit();
    if (count === 0 && removedCount === 0)
        return [];
    const part = items === xs ? items.slice() : items;
    const removed = xs.slice(position, position + removedCount);
    if (count > removedCount) {
        xs.length = size;
        for (let i = length - 1; i >= position + removedCount; --i) {
            xs[i + count - removedCount] = xs[i];
        }
    }
    else {
        for (let i = position + removedCount; i < length; ++i) {
            xs[i + count - removedCount] = xs[i];
        }
        xs.length = size;
    }
    for (let i = 0; i < count; ++i)
        xs[position + i] = part[i];
    return removed;
}
export function cn_concatAll(xs, others) {
    let count = xs.length;
    for (const part of others) {
        count += part.length;
        if (count > 2147483647)
            cn_sizeLimit();
    }
    const result = xs.slice();
    for (const part of others)
        cn_pushAll(result, part);
    return result;
}
export function cn_filled(count, value, copy) {
    if (count < 0)
        cn_trap("invalid argument");
    if (count > 2147483647)
        cn_sizeLimit();
    const result = [];
    for (let index = 0; index < count; ++index)
        result.push(copy(value));
    return result;
}
/** A native search sentinel is an absent Canoa index. */
export function cn_index(n) { return n < 0 ? undefined : n; }
export function cn_arrExtreme(values, cmp, maximum) {
    if (values.length === 0)
        return undefined;
    let best = values[0];
    for (let i = 1; i < values.length; i++) {
        const value = values[i];
        const order = cmp(value, best);
        if (maximum ? order > 0 : order < 0)
            best = value;
    }
    return best;
}
let cn_currentTest;
export let cn_testing = false;
let cn_testFailure;
export function cn_failTest(message, line) {
    if (cn_currentTest !== undefined && cn_testFailure === undefined)
        cn_testFailure = message.replaceAll("\n", "\\n") + " at " + cn_currentTest.file + ":" + line;
}
export function cn_failTestEqual(actual, expected, line) {
    cn_failTest("expected " + expected + ", got " + actual, line);
}
function cn_testTrap(error) {
    const test = cn_currentTest;
    if (test !== undefined)
        cn_print("FAILED " + test.name + ": " + cn_line(error).replace("canoa: ", "").replaceAll("\n", "\\n") + " at " + test.file + ":" + test.line);
    return cn_fail(error);
}
export async function cn_runTests(tests) {
    cn_testing = true;
    cn_start(true);
    const selectors = cn_process?.argv.slice(2) ?? [];
    let start = 0;
    if (selectors.length !== 0) {
        start = tests.findIndex(test => test.name === selectors[0]);
        if (selectors.length !== 1 || start < 0) {
            cn_write(2, cn_utf8Encode("canoa: unknown test " + selectors[0] + "\n"));
            cn_end(2);
            return;
        }
    }
    for (let i = start; i < tests.length; i++) {
        const test = tests[i];
        cn_currentTest = test;
        cn_testFailure = undefined;
        try {
            await test.run();
        }
        catch (error) {
            cn_testTrap(error);
        }
        await cn_waitAll();
        cn_print(cn_testFailure === undefined ? "ok " + test.name : "FAILED " + test.name + ": " + cn_testFailure);
        cn_currentTest = undefined;
    }
    cn_flush();
    cn_end(0);
}
let cn_probes = "";
let cn_probing = false;
export let cn_probed = 0;
/** Whether the probe still writes: its lines stop after 1 MiB of text. */
export function cn_probeOn() {
    return cn_probed < 1 << 20;
}
/** The alias probe (TEST7, point 3): one line on standard error (ir, CD-ir-37). The lines wait in a buffer of
 *  64 KiB, which the end of the process writes out. */
export function cn_probe(func, line, name, text) {
    if (!cn_probing) {
        cn_probing = true;
        cn_process.on("exit", cn_probeFlush);
    }
    const probe = "canoa: probe: " + func + ":" + line + " " + name + " = " + text + "\n";
    cn_probed += probe.length;
    cn_probes += probe;
    if (cn_probes.length > 65536)
        cn_probeFlush();
}
function cn_probeFlush() {
    if (cn_probes === "")
        return;
    const text = cn_probes;
    cn_probes = "";
    cn_write(2, cn_utf8Encode(text));
}
export function cn_testQuote(text) {
    let out = '"';
    for (const c of text) {
        switch (c) {
            case '"':
                out += '\\"';
                break;
            case '\\':
                out += '\\\\';
                break;
            case '\n':
                out += '\\n';
                break;
            case '\r':
                out += '\\r';
                break;
            case '\t':
                out += '\\t';
                break;
            default: out += c.codePointAt(0) < 32 ? "\\u{" + c.codePointAt(0).toString(16) + "}" : c;
        }
    }
    return out + '"';
}
// What a native caller of a generic `public` function passes for a type with no derived item (section 5.5, rule 4).
export function cn_id(v) { return v; }
export function cn_eqPlain(a, b) { return a === b; }
export function cn_cmpNumber(a, b) { return a < b ? -1 : a > b ? 1 : 0; }
export function cn_cmpBig(a, b) { return a < b ? -1 : a > b ? 1 : 0; }
export function cn_cmpBool(a, b) { return a === b ? 0 : a ? 1 : -1; }
/** NaN equals NaN and stands after every other number. */
export function cn_floatCompare(a, b) {
    return a < b ? -1 : a > b ? 1 : a === b ? 0 : a === a ? -1 : b === b ? 1 : 0;
}
export function cn_showPlain(v) { return String(v); }
export function cn_showChar(c) { return String.fromCodePoint(c); }
export function cn_quote(text) { return cn_testQuote(text); }
export function cn_quoteChar(c) { return cn_testQuote(String.fromCodePoint(c)); }
export function cn_testCheck(condition) {
    if (cn_currentTest === undefined)
        cn_trap("test assertion outside a test");
    return condition;
}
export function cn_resultOk(value) { return value.kind === "Ok" ? value.value : undefined; }
export function cn_resultErr(value) { return value.kind === "Err" ? value.error : undefined; }
export function cn_writer(from) { return { s: from === undefined ? "" : cn_written(from), t: "", u: 0 }; }
export function cn_append(w, text) {
    w.t += text;
    if (w.t.length > 16384) {
        w.u = w.t.charCodeAt(0);
        w.s += w.t;
        w.t = "";
    }
}
export function cn_written(w) {
    w.s += w.t;
    w.t = "";
    return w.s;
}
/** The opaque immutable failure value (ERR5). */
export class CnError {
    name;
    message;
    constructor(name, message) { this.name = name; this.message = message; Object.freeze(this); }
}
export function cn_errorFrom(name, message) { return new CnError(name, message); }
/** The `Error` of a native failure (ERR5); a trap and a limit go on. */
export function cn_error(e) {
    if (cn_isTrap(e) || cn_isLimit(e))
        throw e;
    return e instanceof Error ? new CnError(e.name, e.message) : new CnError("Error", String(e));
}
export function cn_errorEq(left, right) { return left.name === right.name && left.message === right.message; }
export function cn_errorShow(value) { return value.name.length === 0 ? value.message : value.message.length === 0 ? value.name : `${value.name}: ${value.message}`; }
/** A string as JSON text (prelude 17.3). */
export function cn_jsonQuote(text) { return JSON.stringify(text); }
const cn_jsonDigits = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
/** `Bytes` as JSON text: Base64 with padding. */
export function cn_jsonBase64(bytes) {
    let out = '"';
    for (let from = 0; from < bytes.length; from += 3) {
        const bits = ((bytes[from] ?? 0) << 16) | ((bytes[from + 1] ?? 0) << 8) | (bytes[from + 2] ?? 0);
        for (let at = 0; at < 4; at += 1) {
            out += at > bytes.length - from ? "=" : cn_jsonDigits.charAt((bits >> (18 - 6 * at)) & 63);
        }
    }
    return out + '"';
}
function cn_jsonBytes(text) {
    if (text.length % 4 !== 0)
        return undefined;
    const body = text.endsWith("==") ? text.slice(0, -2) : text.endsWith("=") ? text.slice(0, -1) : text;
    const out = new Uint8Array(Math.floor((body.length * 6) / 8));
    let bits = 0;
    let count = 0;
    let size = 0;
    for (let at = 0; at < body.length; at += 1) {
        const digit = cn_jsonDigits.indexOf(body.charAt(at));
        if (digit < 0)
            return undefined;
        bits = (bits << 6) | digit;
        count += 6;
        if (count >= 8) {
            count -= 8;
            out[size] = bits >> count;
            size += 1;
            bits &= (1 << count) - 1;
        }
    }
    return bits === 0 ? out : undefined;
}
/** 0 `null`, 1 a boolean, 2 a number, 3 a string, 4 an array, 5 an object. */
function cn_jsonKindOf(value) {
    if (value === null)
        return 0;
    if (typeof value === "boolean")
        return 1;
    if (typeof value === "number")
        return 2;
    if (typeof value === "string")
        return 3;
    return Array.isArray(value) ? 4 : 5;
}
export function cn_jsonParse(text) {
    let root;
    let valid = true;
    try {
        root = JSON.parse(text);
    }
    catch (e) {
        if (!(e instanceof SyntaxError))
            throw e;
        valid = false;
    }
    return { values: [root], places: [0], keys: [undefined], halves: /\\u[dD]/.test(text), valid, error: undefined };
}
function cn_jsonPath(r, at) {
    let path = "$";
    for (let index = 1; index <= at; index += 1) {
        const place = r.places[index];
        path += typeof place === "number" ? `[${place}]` : r.keys[index - 1] === undefined ? `.${place}` : `[${JSON.stringify(place)}]`;
    }
    return path;
}
function cn_jsonFail(r, at, message) {
    r.error ??= { message, path: cn_jsonPath(r, at) };
    return undefined;
}
function cn_jsonExpected(r, at, expected) {
    if (!r.valid)
        return cn_jsonFail(r, at, "invalid JSON");
    const found = ["null", "a boolean", "a number", "a string", "an array", "an object"][cn_jsonKindOf(r.values[at])];
    return cn_jsonFail(r, at, `expected ${expected}, found ${found}`);
}
/**
 * Opens an array (`expected` is -1, or the number of elements), a map (-2) or a record (-3), and gives its count (0
 * for a record); -1 after an error.
 */
export function cn_jsonOpen(r, at, expected) {
    const value = r.values[at];
    const list = Array.isArray(value);
    if (typeof value !== "object" || value === null || list !== expected >= -1) {
        cn_jsonExpected(r, at, expected < -1 ? "an object" : "an array");
        return -1;
    }
    const keys = expected === -2 ? Object.keys(value) : undefined;
    const count = list ? value.length : keys === undefined ? 0 : keys.length;
    if (r.halves && keys !== undefined && !keys.every((key) => key.isWellFormed())) {
        cn_jsonFail(r, at, "half of a surrogate pair");
    }
    else if (at >= 512) {
        cn_jsonFail(r, at, "nesting deeper than 512");
    }
    else if (expected >= 0 && count !== expected) {
        cn_jsonFail(r, at, `expected ${expected} elements, found ${count}`);
    }
    else {
        r.keys[at] = keys;
        return count;
    }
    return -1;
}
export function cn_jsonItem(r, at, index) {
    const value = r.values[at];
    const key = r.keys[at]?.[index];
    r.values[at + 1] = key === undefined ? value[index] : value[key];
    r.places[at + 1] = key ?? index;
    return at + 1;
}
export function cn_jsonKey(r, _at, part) { return r.places[part]; }
/** The member with this name, or -1. */
export function cn_jsonField(r, at, name) {
    const members = r.values[at];
    if (!Object.hasOwn(members, name))
        return -1;
    r.values[at + 1] = members[name];
    r.places[at + 1] = name;
    return at + 1;
}
/** The kind of a value; a missing one is `null`, and an invalid text has the kind -1. */
export function cn_jsonKind(r, at) { return at < 0 ? 0 : r.valid ? cn_jsonKindOf(r.values[at]) : -1; }
export function cn_jsonError(r) { return r.error ?? { message: "invalid JSON", path: "$" }; }
export function cn_jsonMissing(r, at, name) {
    return { message: "missing field", path: `${cn_jsonPath(r, at)}.${name}` };
}
export function cn_jsonUnknown(r, at) {
    const value = r.values[at];
    const found = typeof value === "string" ? JSON.stringify(value) : String(value);
    return { message: `unknown variant ${found}`, path: cn_jsonPath(r, at) };
}
export function cn_jsonString(r, at) {
    const value = r.values[at];
    if (typeof value !== "string")
        return cn_jsonExpected(r, at, "a string");
    return r.halves && !value.isWellFormed() ? cn_jsonFail(r, at, "half of a surrogate pair") : value;
}
export function cn_jsonFloat(r, at) {
    const value = r.values[at];
    return typeof value === "number" ? value : cn_jsonExpected(r, at, "a number");
}
export function cn_jsonF32(r, at) {
    const value = cn_jsonFloat(r, at);
    return value === undefined ? undefined : Math.fround(value);
}
/** A whole number from `low` to `high`, the values of the type `name`. */
export function cn_jsonWhole(r, at, low, high, name) {
    const value = cn_jsonFloat(r, at);
    if (value === undefined)
        return undefined;
    if (!Number.isInteger(value))
        return cn_jsonFail(r, at, "not a whole number");
    return value < low || value > high ? cn_jsonFail(r, at, `out of range for ${name}`) : value + 0;
}
/** An `i64` or a `u64`. */
export function cn_jsonWide(r, at, name) {
    let value;
    if (typeof r.values[at] === "string") {
        const text = cn_jsonString(r, at);
        if (text === undefined)
            return undefined;
        if (!/^-?(0|[1-9][0-9]*)$/.test(text))
            return cn_jsonFail(r, at, "invalid digits");
        // The range has 20 digits at most.
        value = BigInt(text.slice(0, 22));
    }
    else {
        const number = r.values[at];
        if (typeof number !== "number")
            return cn_jsonExpected(r, at, "a number or a string");
        if (!Number.isInteger(number))
            return cn_jsonFail(r, at, "not a whole number");
        value = BigInt(number);
    }
    const fits = value === (name === "i64" ? BigInt.asIntN(64, value) : BigInt.asUintN(64, value));
    return fits ? value : cn_jsonFail(r, at, `out of range for ${name}`);
}
export function cn_jsonBool(r, at) {
    const value = r.values[at];
    return typeof value === "boolean" ? value : cn_jsonExpected(r, at, "a boolean");
}
export function cn_jsonChar(r, at) {
    const text = cn_jsonString(r, at);
    if (text === undefined)
        return undefined;
    const code = text.codePointAt(0);
    if (code === undefined || text.length !== (code > 0xffff ? 2 : 1))
        return cn_jsonFail(r, at, "expected one character");
    return code;
}
export function cn_jsonBytesOf(r, at) {
    const text = cn_jsonString(r, at);
    if (text === undefined)
        return undefined;
    return cn_jsonBytes(text) ?? cn_jsonFail(r, at, "invalid Base64");
}
function cn_httpLower(name) { return name.replace(/[A-Z]/g, (letter) => letter.toLowerCase()); }
function cn_httpAt(headers, name) {
    const lower = cn_httpLower(name);
    return headers.cn_entries.findIndex(([had]) => cn_httpLower(had) === lower);
}
export function cn_httpHeaders(entries) {
    // By the name in small letters, so a long list costs no search for each entry.
    const headers = new Map();
    for (const [name, value] of entries) {
        const lower = cn_httpLower(name);
        headers.set(lower, [headers.get(lower)?.[0] ?? name, value]);
    }
    return { cn_entries: [...headers.values()] };
}
export function cn_httpGet(headers, name) {
    return headers.cn_entries[cn_httpAt(headers, name)]?.[1];
}
export function cn_httpSet(headers, name, value) {
    const at = cn_httpAt(headers, name);
    const had = headers.cn_entries[at];
    if (had === undefined)
        headers.cn_entries.push([name, value]);
    else
        headers.cn_entries[at] = [had[0], value];
}
export function cn_httpEq(left, right) {
    return left.cn_entries.length === right.cn_entries.length
        && left.cn_entries.every(([name, value]) => cn_httpGet(right, name) === value);
}
export function cn_httpShow(headers) {
    const parts = headers.cn_entries.map(([name, value]) => `${cn_testQuote(name)}: ${cn_testQuote(value)}`);
    return parts.length === 0 ? "Headers {}" : `Headers { ${parts.join(", ")} }`;
}
/** `http.fetch` (prelude 19.4): the platform `fetch`, with one limit for the whole response. */
export async function cn_httpFetch(options) {
    const host = globalThis;
    const failed = (kind, message) => ({ kind: "Err", error: { kind, message } });
    let url;
    try {
        url = new host.URL(options.url, host.document?.baseURI ?? host.location?.href);
    }
    catch {
        return failed("InvalidUrl", "invalid URL");
    }
    if (url.protocol !== "http:" && url.protocol !== "https:")
        return failed("InvalidUrl", "invalid URL");
    const limit = options.timeoutMs;
    if (limit !== undefined && limit <= 0)
        return failed("Timeout", "timeout");
    const abort = new host.AbortController();
    let late = false;
    let timer;
    if (limit !== undefined) {
        const end = cn_monotonic() + limit;
        const wait = () => {
            const left = Math.ceil(end - cn_monotonic());
            if (left > 0) {
                timer = setTimeout(wait, Math.min(left, 2147483647));
            }
            else {
                late = true;
                abort.abort();
            }
        };
        wait();
    }
    try {
        const response = await host.fetch(url.href, {
            method: options.method ?? "GET",
            headers: options.headers?.cn_entries ?? [],
            body: options.body ?? null,
            signal: abort.signal,
        });
        const body = new Uint8Array(await response.arrayBuffer());
        // The platform gives each `set-cookie` alone.
        const headers = new Map();
        for (const [name, value] of response.headers) {
            const had = headers.get(name);
            headers.set(name, had === undefined ? value : `${had}, ${value}`);
        }
        return { kind: "Ok", value: { status: response.status, headers: { cn_entries: [...headers] }, body } };
    }
    catch (error) {
        return late ? failed("Timeout", "timeout") : failed("Network", error instanceof Error ? error.message : String(error));
    }
    finally {
        clearTimeout(timer);
    }
}
export function cn_range(a, b, closed) {
    return { first: a, last: closed ? b : b - 1, stride: 1 };
}
export function cn_rangeReversed(r) {
    return { first: r.last, last: r.first, stride: -r.stride };
}
export function cn_rangeStep(r, n) {
    if (n <= 0)
        cn_argTrap();
    const stride = r.stride * n;
    if (stride > 9007199254740991 || stride < -9007199254740991)
        cn_overflowTrap();
    const { first, last } = r;
    if (stride > 0 ? first > last : first < last)
        return { first, last, stride };
    // The difference of two `int` values is not always exact, so the remainders come first.
    const width = Math.abs(stride);
    const mod = (x) => x % width < 0 ? x % width + width : x % width;
    return { first, last: stride > 0 ? last - mod(mod(last) - mod(first)) : last + mod(mod(first) - mod(last)), stride };
}
