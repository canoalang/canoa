export class Counter {
  total: number = 0;
  add(n: number): Counter { this.total += n; return this; }
  get(): number { return this.total; }
  label(prefix: string): string { return `${prefix}${this.total}`; }
}
export const counter: Counter = new Counter();
