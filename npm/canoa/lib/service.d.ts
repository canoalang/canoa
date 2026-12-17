export type Platform = "browser" | "node" | "bun" | "deno";
export type Mode = "debug" | "release";
export interface Label {
    path: string;
    line: number;
    column: number;
    message: string;
}
export interface Diagnostic {
    code: string;
    severity: "error" | "warning" | "hint";
    path: string;
    start: number;
    end: number;
    line: number;
    column: number;
    endLine: number;
    endColumn: number;
    message: string;
    labels: Label[];
    notes: string[];
}
export interface SourceMap {
    version: 3;
    file: string;
    sources: string[];
    sourcesContent: string[];
    names: string[];
    mappings: string;
}
export interface Project {
    version: string;
    root: string;
    packages: {
        name: string | null;
        dir: string;
        src: string;
    }[];
    serverPlatform: Platform;
    optimize: string[];
    diagnostics: Diagnostic[];
}
export interface Transformed {
    code: string | null;
    map: SourceMap | null;
    diagnostics: Diagnostic[];
}
export interface Runtime {
    code: string;
}
export declare class ServiceError extends Error {
    readonly code: number;
    constructor(code: number, message: string);
}
export declare class Service {
    private readonly child;
    private readonly waiting;
    private nextId;
    private buffer;
    private ended;
    constructor(dir: string);
    get running(): boolean;
    request<T>(method: string, params?: object): Promise<T>;
    close(): Promise<void>;
    private read;
    private end;
}
/** One service for each project folder in one process; each user calls `release` one time. */
export declare function acquire(dir: string): Service;
export declare function release(dir: string): void;
/** The real path of the folder of the nearest canoa.json at or above `start`. */
export declare function findProject(start: string): string;
/** The text of a diagnostic for a terminal or the error overlay. */
export declare function describe(d: Diagnostic): string;
