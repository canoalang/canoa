let last = 0;

export function halfOf(value: number): number {
  if (value % 2 !== 0) throw new Error("odd");
  return value / 2;
}

export async function loadNote(id: number): Promise<string | undefined> {
  return id === 0 ? undefined : `note ${id}`;
}

export function addAll(into: number[], more: readonly number[]): void {
  into.push(...more);
}

export function nextId(): number {
  return ++last;
}
