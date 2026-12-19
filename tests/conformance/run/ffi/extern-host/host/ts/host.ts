import type { Point } from "./main.cn.ts";

export function deviceName(): string { return "device"; }
export function nextOf(value: number): number { return value + 1; }
export function share(title: string, tags: readonly string[]): boolean { return title !== "" && tags.length > 0; }
export function say(line: string): void { console.log(line); }
export function find(text: string, by: number): number | null { return text === "" ? null : by; }
export function note(text: string | undefined): string | undefined { return text === undefined ? undefined : `${text}.`; }
export function shift(point: Point, by: number): string { return `${point.label}${point.x + by}`; }
export function half(value: number): number { return value / 2; }
export function initial(text: string): number { return text.codePointAt(0) ?? 0; }
export function large(): number { return 9007199254740992; }
