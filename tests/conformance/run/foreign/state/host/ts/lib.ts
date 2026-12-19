export class Counter { n: number = 0; next(): number { return ++this.n; } }
export const find = (n: number): Counter | undefined => (n > 0 ? new Counter() : undefined);
