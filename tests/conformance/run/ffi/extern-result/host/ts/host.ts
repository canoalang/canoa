export function readSetting(key: string): string {
  if (key === "") throw new Error("no such key");
  return `<${key}>`;
}
export function readCount(key: string): number { return readSetting(key).length - 2; }
export function save(key: string): void { readSetting(key); }
export function lookupText(key: string): number { return readCount(key); }
