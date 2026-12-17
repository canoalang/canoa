import { expect, test } from "bun:test";
import { greet } from "./greet.cn";
import { double, label } from "./math.canoa";

test("typed imports from both Canoa extensions", () => {
  expect(greet({ name: label("Ada") })).toBe("Hello, Ada!");
  expect(double(21)).toBe(42);
});
