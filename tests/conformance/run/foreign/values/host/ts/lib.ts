export const seen: string[] = [];
export class Box {
  v: number = 1;
  next: Box | null = null;
  readonly tags: string[] = ["a", "b"];
  readonly [key: string]: unknown;
  get logged(): number { seen.push("get"); return this.v; }
  set logged(value: number) { seen.push(`set ${value}`); this.v = value; }
  add(a: number, b: number = 0): Box { seen.push(`add ${a} ${b}`); this.v += a + b; return this; }
  self<T>(value: T): T { return value; }
}
export const box: Box = new Box();
export const maybe = (yes: boolean): Box | undefined => (yes ? box : undefined);
export const later = async (n: number): Promise<number> => n + 1;
export const note = (x: unknown): string => { seen.push(JSON.stringify(x) ?? "undefined"); return String(x); };
export type Shape = { kind: "Circle"; r: number } | { kind: "Dot" };
export const kindOf = (shape: Shape): string => shape.kind;
export type Tree = { label: string; kids: Tree[] };
export const numbers: readonly number[] = [1, 2];
export const largest = (...values: number[]): number => Math.max(...values);
export class Sum {
  readonly total: number;
  constructor(...values: number[]) { this.total = values.reduce((a, b) => a + b, 0); }
}
export const data: {
  id: number; name: string | null; when: number; shape: Shape; pairs: Map<string, number>; tree: Tree;
  pos: [number, string]; ids: Set<number>; raw: Uint8Array; failure: Error;
} = {
  id: 7,
  name: null,
  when: 1.5,
  shape: { kind: "Circle", r: 3 },
  pairs: new Map([["a", 1], ["b", 2]]),
  tree: { label: "root", kids: [{ label: "kid", kids: [] }] },
  pos: [1, "x"],
  ids: new Set([1, 2]),
  raw: new Uint8Array([1, 2]),
  failure: new TypeError("bad"),
};
