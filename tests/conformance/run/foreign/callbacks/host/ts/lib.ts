type Event = { x: number; name: string; target: { value: string } | null };
const kept: ((event: Event) => unknown)[] = [];
export function on(listener: (event: Event) => unknown): void {
  kept.push(listener);
}
export function fire(x: number): string {
  return kept
    .map((listener) => String(listener({ x, name: `n${x}`, target: x > 1 ? null : { value: `v${x}` } })))
    .join("|");
}
export function each<T>(xs: readonly T[], f: (x: T, index: number) => string): string {
  return xs.map(f).join(",");
}
export function use(pager: { onPage: (page: number) => void; title?: string }): void {
  pager.onPage(3);
}
export function curried(f: (x: number) => (y: number) => number): number {
  return f(2)(3);
}
export function maybe(f?: (x: number) => number): string {
  return f ? String(f(4)) : "none";
}
export async function later(f: (x: number) => Promise<number>): Promise<number> {
  return (await f(1)) + 1;
}
export function mode(f: () => "on" | "off"): string {
  return f();
}
export const double = (x: number): number => x * 2;
export const total = (p: { xs: number[] }): number => {
  const sum = p.xs.reduce((a, b) => a + b, 0);
  p.xs.push(99);
  return sum;
};
export const shout = (s: string): string => s.toUpperCase();
export const soon = async (x: number): Promise<number> => x + 1;
export const ops: { add: (a: number, b: number) => number } = { add: (a, b) => a + b };
const lines: string[] = [];
export const log = { add: (...parts: unknown[]): void => { lines.push(parts.join(" ")); }, all: (): string => lines.join(";") };
