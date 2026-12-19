// The TypeScript runtime of Canoa (TGT6), the part that M1 needs. `canoa_emit_ts::project_files` embeds this
// file with `include_str!` and writes it after the header line of PRJ6 as `cn_rt.ts`, the one runtime module of
// the build unit. Erasable syntax only; it compiles under the settings of TEST3 and needs no `@types/node`: it
// reaches Node 24 and Bun 1.4 through the small types below. In a browser, where `process` does not exist,
// `print` and the trap line use the console (`language/execution.md`, section 3.7).

// ----- The host -----

type CnFs = { writeSync(fd: number, buffer: Uint8Array, offset: number): number };
type CnProcess = {
  argv: string[];
  env: Record<string, string | undefined>;
  exitCode?: number;
  stdout: { isTTY?: boolean };
  exit(code: number): never;
  on(event: string, listener: (error: unknown) => void): unknown;
  getBuiltinModule(id: "node:fs"): CnFs;
  getBuiltinModule(id: "node:tty"): { isatty(fd: number): boolean };
};
declare const console: { log(text: string): void; error(text: string): void };
declare const TextEncoder: new () => { encode(text: string): Uint8Array };
declare const TextDecoder: new (
  label: string,
  options: { fatal: boolean; ignoreBOM: boolean },
) => { decode(bytes: Uint8Array): string };
declare function queueMicrotask(callback: () => void): void;
declare function setInterval(callback: () => void, ms: number): unknown;
declare function clearInterval(timer: unknown): void;
declare function setTimeout(callback: () => void, ms: number): unknown;
declare const performance: { now(): number };

const cn_process: CnProcess | undefined = (globalThis as unknown as { process?: CnProcess }).process;
let cn_fsModule: CnFs | undefined;
/** The server retry buffer; a non-isolated browser does not expose `SharedArrayBuffer`. */
let cn_sleeper: Int32Array<SharedArrayBuffer> | undefined;

/** Writes every byte to the file descriptor; waits 1 ms after `EAGAIN`; ignores any other error (STR7). */
function cn_write(fd: number, bytes: Uint8Array): void {
  const fs = (cn_fsModule ??= (cn_process as CnProcess).getBuiltinModule("node:fs"));
  for (let at = 0; at < bytes.length; ) {
    try {
      at += fs.writeSync(fd, bytes, at);
    } catch (e) {
      if ((e as { code?: unknown } | null)?.code !== "EAGAIN") return;
      Atomics.wait((cn_sleeper ??= new Int32Array(new SharedArrayBuffer(4))), 0, 0, 1);
    }
  }
}

// ----- Text (`language/numbers-and-text.md`, sections 8.5, 11.6 and 13.2) -----

const cn_encoder = new TextEncoder();
let cn_flat = 0;

/** UTF-8 bytes of `s`. The read of one character flattens a string built with `+=` (STR4); `cn_flat` keeps it. */
export function cn_utf8Encode(s: string): Uint8Array {
  cn_flat ^= s.charCodeAt(0);
  return cn_encoder.encode(s);
}

const cn_decoder = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });

/** The text whose UTF-8 encoding is `b`, with its byte order mark (numbers-and-text, section 12). */
export function cn_utf8Decode(b: Uint8Array): string | undefined {
  try {
    return cn_decoder.decode(b);
  } catch {
    return undefined;
  }
}

export function cn_bytesEq(a: Uint8Array, b: Uint8Array): boolean {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
  return true;
}

/** The order of strings by scalars (STR5): -1, 0 or 1. */
export function cn_strCompare(a: string, b: string): number {
  if (a === b) return 0;
  const n = Math.min(a.length, b.length);
  let i = 0;
  while (i < n && a.charCodeAt(i) === b.charCodeAt(i)) i++;
  if (i === n) return a.length < b.length ? -1 : a.length > b.length ? 1 : 0;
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
const cn_buffer = new Uint8Array(CN_BUFFER);
let cn_used = 0;
/** Set by the start function (section 3.6, step 1): only then does `print` keep bytes in the buffer. */
let cn_underMain = false;
/** Standard output is a terminal: each `print` is written at once (flush point 5). */
let cn_tty = false;

/** `print(x)` with the text of `x`: the text and one line feed, as UTF-8. */
export function cn_print(text: string): void {
  if (cn_process === undefined) {
    console.log(text);
    return;
  }
  const bytes = cn_utf8Encode(text + "\n");
  if (!cn_underMain || cn_tty) {
    cn_write(1, bytes);
    return;
  }
  if (cn_used + bytes.length > CN_BUFFER) cn_flush();
  if (bytes.length > CN_BUFFER) {
    cn_write(1, bytes);
    return;
  }
  if (cn_used === 0) queueMicrotask(cn_flush);
  cn_buffer.set(bytes, cn_used);
  cn_used += bytes.length;
}

/** Writes the bytes that `print` holds. */
export function cn_flush(): void {
  if (cn_used === 0) return;
  const n = cn_used;
  cn_used = 0;
  cn_write(1, cn_buffer.subarray(0, n));
}

// ----- Traps (ERR2, ERR3; `language/execution.md`, section 5) -----

const CN_MARK: symbol = Symbol.for("canoa.trap");

/** Checked unwrap of an optional (ERR2). */
export function cn_unwrap<T>(value: T | undefined): T {
  if (value == null) cn_trap("null value");
  return value;
}

/** Raises the trap with the line `canoa: trap: <text>`: an `Error` marked with `Symbol.for("canoa.trap")`. */
export function cn_trap(text: string): never {
  throw Object.assign(new Error("canoa: trap: " + text), { [CN_MARK]: true });
}

/** Whether `e` is a trap (section 5.8). */
export function cn_isTrap(e: unknown): boolean {
  return typeof e === "object" && e !== null && (e as Record<symbol, unknown>)[CN_MARK] === true;
}

const CN_LIMITS: readonly string[] = [
  "Invalid string length",
  "Invalid array length",
  "Map maximum size exceeded",
  "Set maximum size exceeded",
  "Array buffer allocation failed",
  "Out of memory",
];

/** Whether `e` is a limit of the engine (G10, point 8): never a trap (section 5.6). */
export function cn_isLimit(e: unknown): boolean {
  if (!(e instanceof Error)) return false;
  if (e.name === "InternalError") return e.message === "too much recursion";
  return e.name === "RangeError" && (e.message.startsWith("Maximum call stack size exceeded") || CN_LIMITS.includes(e.message));
}

/** Converts a foreign exception at a native entry, preserving traps and limits. */
export function cn_entry<T>(run: () => T): T {
  try { return run(); }
  catch (error) {
    if (cn_isTrap(error) || cn_isLimit(error)) throw error;
    return cn_trap("foreign exception");
  }
}

/** `cn_entry` for a `public async fn`. */
export async function cn_entryAsync<T>(run: () => Promise<T>): Promise<T> {
  try { return await run(); }
  catch (error) { return cn_entry(() => { throw error; }); }
}

export function cn_overflowTrap(): never {
  return cn_trap("integer overflow");
}
export function cn_divTrap(): never {
  return cn_trap("division by zero");
}
export function cn_convTrap(): never {
  return cn_trap("conversion out of range");
}
export function cn_charTrap(): never {
  return cn_trap("invalid char");
}
export function cn_argTrap(): never {
  return cn_trap("invalid argument");
}
export function cn_indexTrap(): never {
  return cn_trap("index out of range");
}

// spec gap: no chapter spells `assert` in TypeScript; the runtime function keeps the order of evaluation of a call.
/** `assert(condition, message)` outside a `test` block: the trap `assertion failed`; the message is not written (MOD4). */
export function cn_assert(condition: boolean, _message?: string): void {
  if (!condition) cn_trap("assertion failed");
}

// ----- Numbers (`language/numbers-and-text.md`, section 6.1) -----

const CN_MAX = 9007199254740991;

/** The `Checked` product of section 6.1. */
function cn_mul(a: number, b: number): number {
  const t = Math.imul(a, b);
  const p = a * b;
  if (t === p) return t;
  if (p > CN_MAX || p < -CN_MAX) cn_overflowTrap();
  return p;
}

/** NUM5 requires the entire decimal text. Normalize negative zero to the one integer zero. */
export function cn_parseInt(text: string): number | undefined {
  const start = text.charCodeAt(0) === 45 ? 1 : 0;
  if (start === text.length) return undefined;
  for (let i = start; i < text.length; i++) {
    const digit = text.charCodeAt(i);
    if (digit < 48 || digit > 57) return undefined;
  }
  const n = Number(text);
  return Number.isSafeInteger(n) ? n + 0 : undefined;
}

/** The decimal texts and the three names of NUM5; `Number` accepts more. */
export function cn_parseFloat(text: string): number | undefined {
  return /^(?:-?(?:[0-9]+(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?|Infinity)|NaN)$/.test(text) ? Number(text) : undefined;
}

/** `x.toFixed(d)` (NUM6): a trap where the native function throws. */
export function cn_toFixed(x: number, d: number): string {
  if (d < 0 || d > 100) cn_trap("invalid argument");
  return x.toFixed(d);
}

export function cn_charFrom(n: number): number {
  if (n < 0 || n > 1114111 || (n >= 55296 && n <= 57343)) cn_charTrap();
  return n;
}

/** `a ** b` on two `int`: exact; traps for a negative exponent and when the result leaves the range. */
export function cn_intPow(a: number, b: number): number {
  if (b < 0) cn_trap("negative exponent");
  let r = 1;
  let base = a;
  let e = b;
  while (e > 0) {
    if (e % 2 === 1) r = cn_mul(r, base);
    e = Math.trunc(e / 2);
    if (e > 0) base = cn_mul(base, base);
  }
  return r;
}

// ----- The start function (MOD3; `language/execution.md`, section 3.6) -----

/** The line for an error that reaches the start function: the trap line, or the native text of a limit (section 5.6). */
function cn_line(e: unknown): string {
  if (cn_isLimit(e)) return String(e);
  return cn_isTrap(e) ? (e as Error).message : "canoa: trap: foreign exception";
}

/** Step 7 of section 3.6 on a server platform: flush, the line to standard error, status 70. */
function cn_fail(e: unknown): never {
  cn_flush();
  cn_write(2, cn_utf8Encode(cn_line(e) + "\n"));
  return (cn_process as CnProcess).exit(70);
}

let cn_mainDone = false;
let cn_unobserved = false;
let cn_live = 0;
let cn_timer: unknown;

function cn_noop(): void {}

/** Keeps a server process alive while a task is live (section 3.8). */
function cn_arm(): void {
  if (cn_process !== undefined && cn_timer === undefined) cn_timer = setInterval(cn_noop, 2147483647);
}
function cn_disarm(): void {
  if (cn_timer === undefined) return;
  clearInterval(cn_timer);
  cn_timer = undefined;
}

export function cn_start(keepAlive: boolean): void {
  cn_underMain = true;
  const p = cn_process;
  if (p !== undefined) {
    cn_tty = p.getBuiltinModule("node:tty").isatty(1);
    p.on("exit", cn_flush);
    p.on("uncaughtException", cn_mainTrap);
    p.on("unhandledRejection", cn_mainTrap);
    if (keepAlive) cn_arm();
  }
}

export function cn_args(): string[] {
  return cn_underMain && !cn_testing && cn_process !== undefined ? cn_process.argv.slice(2).map((a) => a.toWellFormed()) : [];
}

export function cn_end(status: number): void {
  if (status < 0 || status > 255) cn_convTrap();
  cn_mainDone = true;
  if (cn_process !== undefined) cn_process.exitCode = cn_unobserved ? 70 : status;
  if (cn_live === 0) cn_disarm();
}

/** `process.exit(code)`. */
export function cn_exit(code: number): never {
  if (code < 0 || code > 255) cn_convTrap();
  cn_flush();
  return (cn_process as CnProcess).exit(code);
}

export function cn_mainTrap(e: unknown): void {
  if (cn_currentTest !== undefined) cn_testTrap(e);
  if (cn_process !== undefined) cn_fail(e);
  if (cn_isLimit(e)) throw e;
  console.error(cn_line(e));
}

// ----- Tasks (ASY1, ASY2; `language/execution.md`, section 7.8) -----

export type CnTask<T> = { readonly p: Promise<T>; waiters: number };
let cn_idle: (() => void)[] = [];
export function cn_spawn<T>(start: () => T | Promise<T>): CnTask<T> {
  cn_live += 1;
  if (cn_underMain) cn_arm();
  const t: CnTask<T> = { p: Promise.resolve().then(start), waiters: 0 };
  t.p.then(() => cn_finish(t, false, undefined), (e: unknown) => cn_finish(t, true, e));
  return t;
}
function cn_finish(t: CnTask<unknown>, failed: boolean, e: unknown): void {
  cn_live -= 1;
  if (failed && t.waiters === 0) cn_lost(e);
  if (cn_live !== 0) return;
  const idle = cn_idle;
  cn_idle = [];
  for (const f of idle) f();
  if (cn_mainDone) cn_disarm();
}
function cn_lost(e: unknown): void {
  if (cn_process === undefined || cn_currentTest !== undefined || cn_isLimit(e)) return cn_mainTrap(e);
  cn_flush();
  cn_write(2, cn_utf8Encode(cn_line(e) + "\n"));
  cn_unobserved = true;
  if (cn_underMain) cn_process.exitCode = 70;
}
export function cn_await<T>(t: CnTask<T>): Promise<T> {
  t.waiters += 1;
  return t.p;
}
export async function cn_all<T>(ts: readonly CnTask<T>[]): Promise<T[]> {
  for (const t of ts) t.waiters += 1;
  const results = await Promise.allSettled(ts.map((t) => t.p));
  const values: T[] = [];
  for (const r of results) {
    if (r.status === "rejected") throw r.reason;
    values.push(r.value);
  }
  return values;
}
export function cn_waitAll(): Promise<void> {
  return cn_live === 0 ? Promise.resolve() : new Promise<void>((resolve) => { cn_idle.push(() => resolve()); });
}
/** `time.sleep`: `ms <= 0` still waits for one timer turn, and a long wait runs in steps (CD-prelude-32). */
export function cn_sleep(ms: number): Promise<void> {
  return new Promise<void>((resolve) => { cn_timeout(resolve, cn_monotonic() + ms); });
}
/** A timer can end a fraction of a millisecond early on the clock of `monotonic`, so the end is tested. */
function cn_timeout(done: () => void, end: number): void {
  const left = Math.min(Math.max(Math.ceil(end - cn_monotonic()), 0), 2147483647);
  setTimeout(() => (cn_monotonic() < end ? cn_timeout(done, end) : done()), left);
}
export function cn_monotonic(): number {
  return performance.now();
}
/** `env.get(name)`; Deno refuses a value that is not valid text (CD-prelude-33). */
export function cn_envGet(name: string): string | undefined {
  if (name === "" || name.includes("=") || name.includes("\u0000")) return undefined;
  let v: string | undefined;
  try {
    v = (cn_process as CnProcess).env[name];
  } catch (e) {
    if (e instanceof Error && e.name === "InvalidData") return undefined;
    throw e;
  }
  return typeof v === "string" ? v.toWellFormed() : undefined;
}
/** `html.escape(text)`; the input itself when nothing changes (CD-prelude-35). */
export function cn_htmlEscape(s: string): string {
  let out = "";
  let from = 0;
  for (let at = 0; at < s.length; at += 1) {
    const entity = cn_entity(s.charCodeAt(at));
    if (entity === undefined) continue;
    out += s.slice(from, at) + entity;
    from = at + 1;
  }
  return from === 0 ? s : out + s.slice(from);
}
function cn_entity(unit: number): string | undefined {
  switch (unit) {
    case 34: return "&quot;";
    case 38: return "&amp;";
    case 39: return "&#39;";
    case 60: return "&lt;";
    case 62: return "&gt;";
    default: return undefined;
  }
}

export function cn_unreachable(): never {
  throw new Error("canoa: unreachable");
}

export function cn_strCount(s: string): number {
  let n = 0;
  for (const _scalar of s) n++;
  return n;
}

// The methods of `string` by scalars (STR2, STR3; numbers-and-text, sections 9 and 10). A text with no
// surrogate has one unit for each scalar, so unit positions serve.
const cn_surrogate = /[\uD800-\uDFFF]/;

/** The unit position of the scalar position `p >= 0`, at most the length. */
function cn_unit(s: string, p: number): number {
  let i = 0;
  for (; p > 0 && i < s.length; p--) i += s.codePointAt(i)! > 0xffff ? 2 : 1;
  return i;
}

export function cn_strChars(s: string): number[] {
  return Array.from(s, (c) => c.codePointAt(0)!);
}

export function cn_strAt(s: string, i: number): number | undefined {
  if (i < 0) {
    if (cn_surrogate.test(s)) i += cn_strCount(s);
    else i += s.length;
    if (i < 0) return undefined;
  }
  return s.codePointAt(cn_unit(s, i));
}

export function cn_strSlice(s: string, a: number, b: number = CN_MAX): string {
  if (!cn_surrogate.test(s)) return s.slice(a, b);
  const n = a < 0 || b < 0 ? cn_strCount(s) : 0;
  const from = a < 0 ? Math.max(n + a, 0) : a;
  const to = b < 0 ? Math.max(n + b, 0) : b;
  return from >= to ? "" : s.slice(cn_unit(s, from), cn_unit(s, to));
}

/** A unit position of a match as a scalar position. */
function cn_scalar(s: string, p: number): number | undefined {
  if (p < 0) return undefined;
  return cn_surrogate.test(s) ? cn_strCount(s.slice(0, p)) : p;
}

export function cn_strIndexOf(s: string, t: string): number | undefined {
  return cn_scalar(s, s.indexOf(t));
}

export function cn_strLastIndexOf(s: string, t: string): number | undefined {
  return cn_scalar(s, s.lastIndexOf(t));
}

export function cn_strBefore(s: string, t: string): string | undefined {
  const p = s.indexOf(t);
  return p < 0 ? undefined : s.slice(0, p);
}

export function cn_strAfter(s: string, t: string): string | undefined {
  const p = s.indexOf(t);
  return p < 0 ? undefined : s.slice(p + t.length);
}

export function cn_strBeforeLast(s: string, t: string): string | undefined {
  const p = s.lastIndexOf(t);
  return p < 0 ? undefined : s.slice(0, p);
}

export function cn_strAfterLast(s: string, t: string): string | undefined {
  const p = s.lastIndexOf(t);
  return p < 0 ? undefined : s.slice(p + t.length);
}

export function cn_strStripPrefix(s: string, t: string): string | undefined {
  return s.startsWith(t) ? s.slice(t.length) : undefined;
}

export function cn_strStripSuffix(s: string, t: string): string | undefined {
  return s.endsWith(t) ? s.slice(0, s.length - t.length) : undefined;
}

export function cn_strSplitOnce(s: string, t: string): readonly [string, string] | undefined {
  const p = s.indexOf(t);
  return p < 0 ? undefined : [s.slice(0, p), s.slice(p + t.length)];
}

export function cn_strSplit(s: string, t: string): string[] {
  if (t === "") cn_trap("invalid argument");
  return s.split(t);
}

export function cn_strLines(s: string): string[] {
  const parts = s.split("\n");
  const last = parts.pop()!;
  const lines = parts.map((part) => (part.endsWith("\r") ? part.slice(0, -1) : part));
  if (last !== "") lines.push(last);
  return lines;
}

export function cn_strReplaceAll(s: string, t: string, r: string): string {
  if (t !== "") return s.replaceAll(t, r);
  let out = "";
  let p = 0;
  for (const c of [...s, ""]) {
    out += r.replace(/\$([$&`'])/g, (_all, kind) =>
      kind === "$" ? "$" : kind === "`" ? s.slice(0, p) : kind === "'" ? s.slice(p) : "",
    );
    out += c;
    p += c.length;
  }
  return out;
}

/** The scalars that fill `s` up to `n`. */
function cn_fill(s: string, n: number, f: string): string {
  const m = n - cn_strCount(s);
  if (m <= 0 || f === "") return "";
  if (!cn_surrogate.test(f)) return f.repeat(Math.ceil(m / f.length)).slice(0, m);
  const scalars = [...f];
  return f.repeat(Math.trunc(m / scalars.length)) + scalars.slice(0, m % scalars.length).join("");
}

export function cn_strPadStart(s: string, n: number, f: string): string {
  return cn_fill(s, n, f) + s;
}

export function cn_strPadEnd(s: string, n: number, f: string): string {
  return s + cn_fill(s, n, f);
}

export function cn_strRepeat(s: string, n: number): string {
  if (n < 0) cn_trap("invalid argument");
  return s === "" ? "" : s.repeat(n);
}

// Array growth (TYP5; targets/typescript.md, section 7.12).
export function cn_sizeLimit(): never {
  const error = new RangeError("Invalid array length");
  if (cn_underMain && cn_process !== undefined) cn_fail(error);
  throw error;
}

export function cn_sized<T>(xs: T[]): T[] {
  if (xs.length > 2147483647) cn_sizeLimit();
  return xs;
}

/** A spread argument must not use the host's argument stack or mutate before the size test. */
export function cn_pushAll<T>(xs: T[], items: T[]): void {
  const count = items.length;
  if (xs.length + count > 2147483647) cn_sizeLimit();
  for (let index = 0; index < count; index++) xs.push(items[index]!);
}

export function cn_swap<T>(xs: T[], i: number, j: number): void {
  if (i < 0 || j < 0 || i >= xs.length || j >= xs.length) cn_indexTrap();
  const old = xs[i]!;
  xs[i] = xs[j]!;
  xs[j] = old;
}

export function cn_spliceAll<T>(xs: T[], start: number, deleteCount: number, items: T[]): T[] {
  const length = xs.length;
  const position = start < 0 ? Math.max(0, length + start) : Math.min(start, length);
  const removedCount = Math.min(Math.max(deleteCount, 0), length - position);
  const count = items.length;
  const size = length - removedCount + count;
  if (size > 2147483647) cn_sizeLimit();
  if (count === 0 && removedCount === 0) return [];
  const part = items === xs ? items.slice() : items;
  const removed = xs.slice(position, position + removedCount);
  if (count > removedCount) {
    xs.length = size;
    for (let i = length - 1; i >= position + removedCount; --i) {
      xs[i + count - removedCount] = xs[i]!;
    }
  } else {
    for (let i = position + removedCount; i < length; ++i) {
      xs[i + count - removedCount] = xs[i]!;
    }
    xs.length = size;
  }
  for (let i = 0; i < count; ++i) xs[position + i] = part[i]!;
  return removed;
}

export function cn_concatAll<T>(xs: T[], others: T[][]): T[] {
  let count = xs.length;
  for (const part of others) {
    count += part.length;
    if (count > 2147483647) cn_sizeLimit();
  }
  const result = xs.slice();
  for (const part of others) cn_pushAll(result, part);
  return result;
}

export function cn_filled<T>(count: number, value: T, copy: (value: T) => T): T[] {
  if (count < 0) cn_trap("invalid argument");
  if (count > 2147483647) cn_sizeLimit();
  const result: T[] = [];
  for (let index = 0; index < count; ++index) result.push(copy(value));
  return result;
}

/** A native search sentinel is an absent Canoa index. */
export function cn_index(n: number): number | undefined { return n < 0 ? undefined : n; }

export function cn_arrExtreme<T>(values: readonly T[], cmp: (a: T, b: T) => number, maximum: boolean): T | undefined {
  if (values.length === 0) return undefined;
  let best = values[0] as T;
  for (let i = 1; i < values.length; i++) {
    const value = values[i] as T;
    const order = cmp(value, best);
    if (maximum ? order > 0 : order < 0) best = value;
  }
  return best;
}

export type CnTest = { readonly name: string; readonly file: string; readonly line: number; readonly run: () => void | Promise<void> };
let cn_currentTest: CnTest | undefined;
let cn_testing = false;
let cn_testFailure: string | undefined;
export function cn_failTest(message: string, line: number): void {
  if (cn_currentTest !== undefined && cn_testFailure === undefined) cn_testFailure = message.replaceAll("\n", "\\n") + " at " + cn_currentTest.file + ":" + line;
}
export function cn_failTestEqual(actual: string, expected: string, line: number): void {
  cn_failTest("expected " + expected + ", got " + actual, line);
}
function cn_testTrap(error: unknown): never {
  const test = cn_currentTest;
  if (test !== undefined) cn_print("FAILED " + test.name + ": " + cn_line(error).replace(/^canoa: /, "").replaceAll("\n", "\\n") + " at " + test.file + ":" + test.line);
  return cn_fail(error);
}
export async function cn_runTests(tests: readonly CnTest[]): Promise<void> {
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
    const test = tests[i]!;
    cn_currentTest = test;
    cn_testFailure = undefined;
    try { await test.run(); } catch (error) { cn_testTrap(error); }
    await cn_waitAll();
    cn_print(cn_testFailure === undefined ? "ok " + test.name : "FAILED " + test.name + ": " + cn_testFailure);
    cn_currentTest = undefined;
  }
  cn_flush();
  cn_end(0);
}
export function cn_testQuote(text: string): string {
  let out = '"';
  for (const c of text) {
    switch (c) {
      case '"': out += '\\"'; break;
      case '\\': out += '\\\\'; break;
      case '\n': out += '\\n'; break;
      case '\r': out += '\\r'; break;
      case '\t': out += '\\t'; break;
      default: out += c.codePointAt(0)! < 32 ? "\\u{" + c.codePointAt(0)!.toString(16) + "}" : c;
    }
  }
  return out + '"';
}

export function cn_testCheck(condition: boolean): boolean {
  if (cn_currentTest === undefined) cn_trap("test assertion outside a test");
  return condition;
}

export type CnResult<T, E> = { readonly kind: "Ok"; value: T } | { readonly kind: "Err"; error: E };
export function cn_resultOk<T, E>(value: CnResult<T, E>): T | undefined { return value.kind === "Ok" ? value.value : undefined; }
export function cn_resultErr<T, E>(value: CnResult<T, E>): E | undefined { return value.kind === "Err" ? value.error : undefined; }

/** The opaque immutable failure value (ERR5). */
/** The buffer of a `TextWriter` (STR4). */
export type CnTextWriter = { s: string };

export class CnError {
  declare private readonly cn_errorBrand: void;
  readonly name: string;
  readonly message: string;
  constructor(name: string, message: string) { this.name = name; this.message = message; Object.freeze(this); }
}
export function cn_errorFrom(name: string, message: string): CnError { return new CnError(name, message); }
/** The `Error` of a native failure (ERR5); a trap and a limit go on. */
export function cn_error(e: unknown): CnError {
  if (cn_isTrap(e) || cn_isLimit(e)) throw e;
  return e instanceof Error ? new CnError(e.name, e.message) : new CnError("Error", String(e));
}
export function cn_errorEq(left: CnError, right: CnError): boolean { return left.name === right.name && left.message === right.message; }
export function cn_errorShow(value: CnError): string { return value.name.length === 0 ? value.message : value.message.length === 0 ? value.name : `${value.name}: ${value.message}`; }
