const listeners: ((n: number) => void)[] = [];
export function on(listener: (n: number) => void): void { listeners.push(listener); }
export function emit(n: number): void { listeners.forEach((listener) => listener(n)); }
export function each(xs: readonly number[], f: (x: number, i: number) => void): void { xs.forEach(f); }
export function join(xs: readonly number[], f: (x: number) => string): string { return xs.map(f).join(","); }
