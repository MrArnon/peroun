// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const css: string = readFileSync(
  new URL("../../src/chat/context-bar.css", import.meta.url),
  "utf8",
).replace(/\/\*[\s\S]*?\*\//g, "");

test("the_bar_hover_target_is_taller_than_its_track", () => {
  const rule = css.match(/(?:^|\})\s*\.context-bar\s*\{([^}]*)\}/);
  expect(rule).not.toBeNull();
  expect(rule?.[1]).toMatch(/padding-block\s*:\s*var\(--space-1\)/);
});
