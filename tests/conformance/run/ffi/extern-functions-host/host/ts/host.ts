const listeners: ((value: number | undefined) => void)[] = [];
export function listen(_name: string, done: (value: number | undefined) => void): void { listeners.push(done); }
export function fire(value: number | undefined): void { for (const listener of listeners) listener(value); }
export function counter(): () => number {
  let count = 0;
  return () => (count += 1);
}
