import {
  both, boxed, count, first, indexOf, largest, mapped, text, twice, unboxed,
  cn_cmp_Item, cn_copy_Box, cn_copy_Item, cn_copy_Point, cn_copy_Shape, cn_eq_Box, cn_eq_Item, cn_eq_Point, cn_eq_Shape, cn_inner_Shape,
  cn_show_Item, cn_show_Point, cn_show_Shape, type Box, type Item, type Shape,
} from "./api.cn.ts";
import {
  cn_cmpBig, cn_cmpBool, cn_cmpNumber, cn_eqPlain, cn_floatCompare, cn_id, cn_quote, cn_quoteChar, cn_showChar, cn_showPlain, cn_strCompare,
} from "../../cn_rt.ts";

export function calls(): string {
  const out: string[] = [];
  const item: Item = { name: "a", tags: ["x"] };
  // A result is owned by the caller: a change of it leaves the argument as it is.
  const pair = twice(item, cn_copy_Item);
  pair[0]!.tags.push("y");
  const head = first([item], cn_copy_Item)!;
  head.name = "b";
  out.push(cn_show_Item(item), text(item, pair, cn_copy_Item, cn_show_Item, cn_show_Item), cn_show_Item(head));
  out.push(`${first<number>([], cn_id) === undefined}`);
  out.push(`${indexOf([item, head], { name: "b", tags: ["x"] }, cn_copy_Item, cn_eq_Item)} ${indexOf(["p"], "q", cn_id, cn_eqPlain)}`);
  const shape: Shape = { kind: "Named", name: "s" };
  out.push(`${indexOf<Shape>([{ kind: "Empty" }, shape], { kind: "Named", name: "s" }, cn_copy_Shape, cn_eq_Shape)}`);
  out.push(text<Shape>(shape, [shape, { kind: "Empty" }], cn_copy_Shape, cn_show_Shape, cn_inner_Shape));
  out.push([...count(["k", "l", "k"], cn_id, cn_eqPlain)].map(([k, n]) => `${k}${n}`).join(" "));
  out.push(`${largest([3, 9, 4], 0, cn_id, cn_eqPlain, cn_cmpNumber)} ${largest(["b", "a"], "", cn_id, cn_eqPlain, cn_strCompare)}`);
  out.push(`${largest([1.5, NaN, 2.5], 0.5, cn_id, cn_eqPlain, cn_floatCompare)} ${largest([false, true], false, cn_id, cn_eqPlain, cn_cmpBool)}`);
  out.push(`${largest([3n, 9n], 4n, cn_id, cn_eqPlain, cn_cmpBig)} ${text(97, [98], cn_id, cn_showChar, cn_quoteChar)}`);
  out.push(largest([head, item], item, cn_copy_Item, cn_eq_Item, cn_cmp_Item).name);
  out.push(text("s", ["t"], cn_id, cn_id, cn_quote));
  const point = { x: 1, y: 2 };
  out.push(both(point, 5, [[point, 5], [{ x: 1, y: 2 }, 4]], cn_copy_Point, cn_id, cn_show_Point, cn_show_Point, cn_eq_Point, cn_eqPlain, cn_cmpNumber, cn_showPlain, cn_showPlain));
  out.push(mapped([1, 2], (x) => `n${x}`, cn_id, cn_id).join(" "));
  const box = boxed(item, undefined, cn_copy_Item);
  box.value.tags.push("z");
  out.push(`${item.tags.length} ${unboxed(box, cn_copy_Item, cn_show_Item, cn_show_Item)}`);
  const copyBox = (b: Box<Item>): Box<Item> => cn_copy_Box(b, cn_copy_Item);
  const eqBox = (a: Box<Item>, b: Box<Item>): boolean => cn_eq_Box(a, b, cn_eq_Item);
  out.push(`${indexOf([box], copyBox(box), copyBox, eqBox)}`);
  return out.join("\n");
}
