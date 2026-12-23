// The programs of the trap tests of cn_rt.test.ts: `child.ts <scene> [args]` runs one scene under the start function.
import { cn_assert, cn_convTrap, cn_divTrap, cn_intPow, cn_overflowTrap, cn_print, cn_start, cn_end, cn_args, cn_mainTrap, cn_trap, cn_sizeLimit, cn_spliceAll, cn_concatAll, cn_filled } from "../cn_rt.ts";

let cn_t1 = 0;
const add = (a: number, b: number): number =>
  (cn_t1 = a + b, cn_t1 !== (cn_t1 | 0) && (cn_t1 > 9007199254740991 || cn_t1 < -9007199254740991) && cn_overflowTrap(), cn_t1);
const deeper = (n: number): number => deeper(n + 1) + 1;

function main(args: string[]): number | void {
  const scene = args[0];
  if (scene === "args") {
    cn_print(args.slice(1).join("|"));
    return;
  }
  if (scene === "status") {
    cn_print("seven");
    return 7;
  }
  if (scene === "status-range") return 256;
  if (scene === "void" || scene === "modules") {
    cn_print("a");
    cn_print("b");
    return;
  }
  if (scene === "big") {
    for (let i = 0; i < 3000; i++) cn_print(`${i} ` + "x".repeat(95 - String(i).length));
    cn_print("y".repeat(70000));
    cn_print(String(add(9007199254740991, 1)));
    return;
  }
  cn_print("before");
  if (scene === "array-limit") {
    try { cn_sizeLimit(); } catch { cn_print("continued past the limit"); }
  }
  if (scene === "array-splice-limit") {
    const full = new Proxy<number[]>([], { get: () => 2147483647 });
    try { cn_spliceAll(full, 0, 0, [1]); } catch { cn_print("continued past the limit"); }
  }
  if (scene === "array-concat-limit") {
    const full = new Proxy<number[]>([], { get: () => 2147483647 });
    try { cn_concatAll(full, [[1]]); } catch { cn_print("continued past the limit"); }
  }
  if (scene === "array-filled-negative") cn_filled(-1, 1, (value) => value);
  if (scene === "array-filled-limit") {
    try { cn_filled(2147483648, 1, (value) => { cn_print("copied"); return value; }); }
    catch { cn_print("continued past the limit"); }
  }
  const zero = args.length - 1;
  if (scene === "overflow") cn_print(String(add(9007199254740991, 1)));
  if (scene === "division") cn_print(String((zero === 0 && cn_divTrap(), Math.trunc(7 / zero) + 0)));
  if (scene === "assert") cn_assert(zero === 1, "never written");
  if (scene === "trap") cn_trap("two words\nand a second line");
  if (scene === "conversion") cn_print(String((cn_t1 = Math.floor(NaN), cn_t1 >= -9007199254740991 && cn_t1 <= 9007199254740991 || cn_convTrap(), cn_t1 + 0)));
  if (scene === "exponent") cn_print(String(cn_intPow(2, zero - 1)));
  if (scene === "foreign") throw new Error("not a trap");
  if (scene === "limit") cn_print(String(deeper(0)));
}

type Loader = { argv: string[]; getBuiltinModule(id: string): unknown };
const host = (globalThis as unknown as { process: Loader }).process;
declare const console: { error(text: string): void };
if (host.argv[2] === "modules") {
  // One line on standard error for each native module that the runtime loads.
  const load = host.getBuiltinModule;
  host.getBuiltinModule = (id) => { console.error(id); return load.call(host, id); };
}
cn_start(false);
try { cn_end(main(cn_args()) ?? 0); } catch (cn_e) { cn_mainTrap(cn_e); }
