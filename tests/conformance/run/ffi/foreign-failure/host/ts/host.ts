export function readSetting(key: string): string {
  if (key === "theme") { return "dark"; }
  throw new Error("no such key");
}
