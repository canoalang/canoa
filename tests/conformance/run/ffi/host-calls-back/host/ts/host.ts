import { touch, list, mapOf, keepRow, setIndex, hook, addTo, type Row } from "./main.cn.ts";
export function readRows(_xs: readonly Row[], n: number): string { const r = touch(n); return `${r}`; }
export function changeRows(xs: Row[], n: number): number { xs.push({ id: n, tags: [] }); xs[0]!.tags.push("host"); return touch(n); }
export function changeMap(m: Map<string, number[]>, n: number): void { m.set("host", [n]); touch(n); m.get("host")!.push(n); }
export function changeNum(t: number, n: number): { result: number; p0: number } { const r = touch(n); return { result: r, p0: t + 100 }; }
export function changeText(t: string): string { touch(1); return t + "!"; }
export function eachRow(xs: readonly Row[], f: (r: Row) => number): number { let s = 0; for (const x of xs) s += f(x); return s; }
export function boundary(): string {
  const r: Row = { id: 10, tags: ["r"] }; keepRow(r); r.tags.push("later");
  const l = list(); l[0]!.tags.push("mine"); l.push(r);
  const m = new Map<string, number[]>([["m", [1]]]); setIndex(m); m.get("m")!.push(2); m.set("n", []);
  const o = mapOf(); o.get("m")!.push(3); o.set("q", []);
  hook((xs) => xs.length + 1); hook((xs) => { touch(7); return xs[0]!; });
  const a = [1]; const c = addTo(a, 5);
  return `${l.length} ${o.size} ${m.size} ${c} ${a.length}`;
}
export function give(m: ReadonlyMap<string, number[]>): Map<string, number[]> { return new Map([...m].map(([k, v]) => [k, [...v]])); }
