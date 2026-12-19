export function last<T>(xs: readonly T[], cn_p0_copy: (v: T) => T): T | undefined {
  return xs.length === 0 ? undefined : cn_p0_copy(xs[xs.length - 1] as T);
}
export function larger<T>(a: T, b: T, copy: (v: T) => T, _eq: (a: T, b: T) => boolean, cmp: (a: T, b: T) => number): T {
  return copy(cmp(a, b) < 0 ? b : a);
}
export function keep<T>(value: T, log: string, copy: (v: T) => T, show: (v: T) => string, _inner: (v: T) => string): { result: T; p1: string } {
  return { result: copy(value), p1: `${log}kept ${show(value)}` };
}
export function pick<A, B>(
  a: A, b: B, seen: A[],
  copyA: (v: A) => A, copyB: (v: B) => B,
  showA: (v: A) => string, _innerA: (v: A) => string, eqA: (a: A, b: A) => boolean,
  eqB: (a: B, b: B) => boolean,
): B {
  if (showA(a) !== "" && !seen.some((s) => eqA(s, a))) seen.push(copyA(a));
  return eqB(b, b) ? copyB(b) : b;
}
