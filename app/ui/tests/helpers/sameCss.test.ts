import { expect, test } from "vitest";
import { sameCss } from "./sameCss";

test("a zero inside a function is the same with or without its unit", () => {
  expect(sameCss("minmax(0, 3fr)", "minmax(0px, 3fr)")).toBe(true);
  expect(sameCss("minmax(0px, 3fr)", "minmax(0, 3fr)")).toBe(true);
  expect(sameCss("minmax(0, 3fr) minmax(0, 1fr)", "minmax(0px, 3fr) minmax(0px, 1fr)")).toBe(true);
});

test("a two-value translate's trailing zero is as if absent", () => {
  expect(sameCss("-158px 0", "-158px")).toBe(true);
  expect(sameCss("-158px", "-158px 0")).toBe(true);
  expect(sameCss("-158px 0px", "-158px")).toBe(true);
});

test("different values stay different", () => {
  expect(sameCss("1px", "2px")).toBe(false);
  expect(sameCss("minmax(0, 3fr)", "minmax(0, 1fr)")).toBe(false);
  expect(sameCss("minmax(1px, 3fr)", "minmax(0, 3fr)")).toBe(false);
  expect(sameCss("-158px 4px", "-158px")).toBe(false);
  expect(sameCss("-158px 0", "-150px")).toBe(false);
});
