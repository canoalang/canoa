// npm/canoa/src/service.ts: the client of `canoa service --stdio`, shared by canoa/vite and canoa/bun.
import { spawn, type ChildProcess } from "node:child_process";
import { existsSync, realpathSync } from "node:fs";
import type { Socket } from "node:net";
import path from "node:path";
import { binaryPath } from "./binary.ts";

export type Platform = "browser" | "node" | "bun" | "deno";
export type Mode = "debug" | "release";

export interface Label { path: string; line: number; column: number; message: string }
export interface Diagnostic {
  code: string; severity: "error" | "warning" | "hint"; path: string;
  start: number; end: number; line: number; column: number; endLine: number; endColumn: number;
  message: string; labels: Label[]; notes: string[];
}
export interface SourceMap {
  version: 3; file: string; sources: string[]; sourcesContent: string[]; names: string[]; mappings: string;
}
export interface Project {
  version: string; root: string; packages: { name: string | null; dir: string; src: string }[];
  serverPlatform: Platform; optimize: string[]; diagnostics: Diagnostic[];
}
export interface Transformed { code: string | null; map: SourceMap | null; diagnostics: Diagnostic[] }
export interface Runtime { code: string }

export class ServiceError extends Error {
  readonly code: number;
  constructor(code: number, message: string) {
    super(message);
    this.code = code;
  }
}

/** A pipe keeps the process alive only while a request waits for its answer. Bun's pipes have no `ref`. */
function hold(pipe: unknown, on: boolean): void {
  const socket = pipe as Partial<Socket>;
  if (on) socket.ref?.();
  else socket.unref?.();
}

interface Waiter { resolve: (value: unknown) => void; reject: (error: Error) => void }

export class Service {
  private readonly child: ChildProcess;
  private readonly waiting = new Map<number, Waiter>();
  private nextId = 1;
  private buffer = Buffer.alloc(0);
  private ended: Error | undefined;

  constructor(dir: string) {
    this.child = spawn(binaryPath(), ["service", "--stdio"], { cwd: dir, stdio: ["pipe", "pipe", "inherit"], windowsHide: true });
    this.child.stdout!.on("data", (chunk: Buffer) => this.read(chunk));
    this.child.stdin!.on("error", (error) => this.end(error));
    this.child.on("error", (error) => this.end(error));
    this.child.on("close", (code, signal) => this.end(new Error(`canoa service ended (${signal ?? `status ${code}`})`)));
    this.child.unref();
    hold(this.child.stdin, false);
    hold(this.child.stdout, false);
  }

  get running(): boolean {
    return this.ended === undefined;
  }

  request<T>(method: string, params: object = {}): Promise<T> {
    if (this.ended) return Promise.reject(this.ended);
    const id = this.nextId++;
    const body = Buffer.from(JSON.stringify({ jsonrpc: "2.0", id, method, params }), "utf8");
    this.child.stdin!.write(Buffer.concat([Buffer.from(`Content-Length: ${body.length}\r\n\r\n`, "ascii"), body]));
    if (this.waiting.size === 0) {
      this.child.ref();
      hold(this.child.stdout, true);
    }
    return new Promise<T>((resolve, reject) => {
      this.waiting.set(id, { resolve: resolve as (value: unknown) => void, reject });
    });
  }

  async close(): Promise<void> {
    if (this.ended) return;
    await this.request("shutdown").catch(() => undefined);
    this.child.stdin!.end();
  }

  private read(chunk: Buffer): void {
    this.buffer = Buffer.concat([this.buffer, chunk]);
    for (;;) {
      const head = this.buffer.indexOf("\r\n\r\n");
      if (head < 0) return;
      const length = Number(/^Content-Length: *(\d+)$/im.exec(this.buffer.subarray(0, head).toString("ascii"))?.[1]);
      if (!Number.isSafeInteger(length)) return this.end(new Error("canoa service: a frame without Content-Length"));
      if (this.buffer.length < head + 4 + length) return;
      let message;
      try {
        message = JSON.parse(this.buffer.subarray(head + 4, head + 4 + length).toString("utf8"));
        if (message === null || typeof message !== "object") throw new Error("Invalid response");
      } catch {
        return this.end(new Error("canoa service: invalid JSON response"));
      }
      this.buffer = this.buffer.subarray(head + 4 + length);
      const waiter = this.waiting.get(message.id);
      if (!waiter) continue;
      this.waiting.delete(message.id);
      if (this.waiting.size === 0) {
        this.child.unref();
        hold(this.child.stdout, false);
      }
      if (message.error) waiter.reject(new ServiceError(message.error.code, message.error.message));
      else waiter.resolve(message.result);
    }
  }

  private end(error: Error): void {
    this.ended ??= error;
    for (const waiter of this.waiting.values()) waiter.reject(this.ended);
    this.waiting.clear();
    this.child.unref();
    hold(this.child.stdout, false);
    this.child.stdin?.destroy();
    this.child.stdout?.destroy();
    if (this.child.exitCode === null && this.child.signalCode === null) this.child.kill();
    for (const [dir, entry] of shared) if (entry.service === this) shared.delete(dir);
  }
}

const shared = new Map<string, { service: Service; users: number }>();

/** One service for each project folder in one process; each user calls `release` one time. */
export function acquire(dir: string): Service {
  const entry = shared.get(dir) ?? { service: new Service(dir), users: 0 };
  entry.users += 1;
  shared.set(dir, entry);
  return entry.service;
}

export function release(dir: string): void {
  const entry = shared.get(dir);
  if (!entry || --entry.users > 0) return;
  shared.delete(dir);
  void entry.service.close();
}

/** The real path of the folder of the nearest canoa.json at or above `start`. */
export function findProject(start: string): string {
  for (let dir = path.resolve(start); ; dir = path.dirname(dir)) {
    if (existsSync(path.join(dir, "canoa.json"))) return realpathSync(dir);
    if (path.dirname(dir) === dir) throw new Error(`canoa: no canoa.json in ${start} or a folder above it.`);
  }
}

/** The text of a diagnostic for a terminal or the error overlay. */
export function describe(d: Diagnostic): string {
  return [
    `${d.code}: ${d.message}`,
    ...d.labels.map((l) => `  ${l.path}:${l.line}:${l.column + 1}: ${l.message}`),
    ...d.notes.map((note) => `  note: ${note}`),
  ].join("\n");
}
