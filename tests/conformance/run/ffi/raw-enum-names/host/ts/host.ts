import type { all, field, Same } from "./main.cn.ts";
// A TypeScript raw value is the variant itself, so there is no list and no lookup.
const fields: field[] = ["a", "b"];
const alls: all[] = [1, 2];
const sames: Same[] = [1, 2];
export function listed(): string { return `${fields.join(", ")} true ${alls.join(", ")} true ${sames.join(", ")} true`; }
