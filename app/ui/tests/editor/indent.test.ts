import { expect, test } from "vitest";
import { guessIndent } from "../../src/editor/indent";

test("indentation_is_guessed", () => {
  expect(guessIndent("if a:\n  b\n  c\n    d\n    e\n  f\n")).toBe("  ");
  expect(guessIndent("x {\n    a\n        b\n    c\n        d\n}\n")).toBe("    ");
  expect(guessIndent("x {\n\ta\n\t\tb\n\tc\n}\n")).toBe("\t");
  expect(guessIndent("")).toBe("    ");
  expect(guessIndent("a\nb\nc\n")).toBe("    ");
});
