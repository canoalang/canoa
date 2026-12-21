// The host file of the extern functions of `storage.cn` (FFI2).
export function readItem(key: string): string | undefined {
  return localStorage.getItem(key) ?? undefined;
}

export function writeItem(key: string, value: string): void {
  localStorage.setItem(key, value);
}
