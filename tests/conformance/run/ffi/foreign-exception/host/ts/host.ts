export function broken(n: number): number {
  throw new Error(`host failed ${n}`);
}
