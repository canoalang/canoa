export function twice(x: number): number {
  return x * 2;
}

export function half(x: number): number {
  if (x % 2 !== 0) throw new Error("odd");
  return x / 2;
}
