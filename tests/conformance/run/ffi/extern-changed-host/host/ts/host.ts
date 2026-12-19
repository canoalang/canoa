export function push(xs: number[], value: number): void { xs.push(value); }
export function bump(n: number): number { return n + 1; }
export function take(stock: number, count: number): { result: boolean; p0: number } {
  return stock < count ? { result: false, p0: stock } : { result: true, p0: stock - count };
}
export function append(text: string, part: string): string { return text + part; }
export function spoil(ids: number[]): void { ids[0] = 0.5; }
