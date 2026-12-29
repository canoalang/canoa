import { statSync } from "node:fs";

export function modifiedAt(path: string): number {
  return Math.trunc(statSync(path).mtimeMs);
}
