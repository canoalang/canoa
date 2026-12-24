import {
  check, cn_copy_LoadError, cn_show_LoadError, cn_show_Missing, cn_inner_LoadError, describe, load, parse, retry, save, settle, traced,
  type LoadError,
} from "./api.cn.ts";
import { cn_id, type CnResult } from "../../cn_rt.ts";

function told(result: CnResult<string, LoadError>): string {
  if (result.kind === "Ok") return result.value;
  const error = result.error;
  switch (error.kind) {
    case "NotFound": return `${error.missing.key}: ${error.missing.tried.join("+")}`;
    case "Denied": return `code ${error.code}`;
    case "Busy": return "is busy";
  }
}
export function calls(): string {
  const out: string[] = [];
  for (const key of ["a", "xy", "door", ""]) {
    const result = load(key);
    out.push(told(result));
    if (result.kind === "Err") out.push(`${describe(result.error)}; ${cn_show_LoadError(result.error)}`);
  }
  const saved = [save("k"), save("")];
  out.push(saved.map((one) => one.kind === "Ok" ? "saved" : cn_show_Missing(one.error)).join(" "));
  out.push([check("abc"), check(""), check("abcd")].map((one) => one.kind === "Ok" ? `${one.value}` : one.error).join(" "));
  out.push([parse("7"), parse("x")].map((one) => one.kind === "Ok" ? `${one.value}` : one.error.message).join(" "));
  const made: LoadError = { kind: "NotFound", missing: { key: "k", tried: ["here"] } };
  out.push(describe(made), settle({ kind: "Ok", value: 3 }), settle({ kind: "Err", error: made }));
  const more = traced<number, LoadError>({ kind: "Err", error: made }, 5, cn_id, cn_copy_LoadError, cn_show_LoadError, cn_inner_LoadError);
  if (more.kind === "Err" && more.error.error.kind === "NotFound") {
    more.error.error.missing.tried.push("there");
    out.push(`${more.error.at} ${describe(more.error.error)} ${describe(made)}`);
  }
  out.push(settle(retry((n) => ({ kind: "Ok", value: n }))));
  out.push(settle(retry((n) => n === 1 ? { kind: "Err", error: made } : { kind: "Ok", value: n })));
  out.push(settle(retry((n) => ({ kind: "Err", error: { kind: "Denied", code: n } }))));
  return out.join("\n");
}
