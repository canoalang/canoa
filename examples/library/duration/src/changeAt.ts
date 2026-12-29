import { statSync } from "node:fs";

export function changedAt(path: string): number {
  return Math.trunc(statSync(path).mtimeMs);
}
