import { expect, test } from "vitest";
import { shortcutLabel } from "../../src/keyboard";

test("an_alt_row_has_no_label_off_macos", () => {
  expect(shortcutLabel("previousNeedsYou", "other")).toBe("");
  expect(shortcutLabel("previousNeedsYou", "mac")).toBe("⌘⌥⇧J");
  expect(shortcutLabel("nextNeedsYou", "other")).toBe("Ctrl+Shift+J");
  expect(shortcutLabel("previousSession", "other")).toBe("Ctrl+Shift+Tab");
});
