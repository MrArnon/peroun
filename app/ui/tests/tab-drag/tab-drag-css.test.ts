// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const css: string = readFileSync(
  new URL("../../src/workspace/tab-drag.css", import.meta.url),
  "utf8",
).replace(/\/\*[\s\S]*?\*\//g, "");

// Removes every block whose prelude matches, braces balanced, so nested rules go with it.
function without(source: string, prelude: RegExp): string {
  let out = source;
  for (;;) {
    const m = prelude.exec(out);
    if (!m) return out;
    const open = out.indexOf("{", m.index);
    let depth = 0;
    let end = open;
    for (; end < out.length; end++) {
      if (out[end] === "{") depth++;
      else if (out[end] === "}" && --depth === 0) break;
    }
    out = out.slice(0, m.index) + out.slice(end + 1);
  }
}

test("tab_drag_css_uses_tokens_and_guards_motion", () => {
  expect(css.trim().length).toBeGreaterThan(0);
  expect(css).not.toMatch(/#[0-9a-fA-F]{3,8}\b/);
  expect(css).not.toMatch(/\b(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch)\(/);
  expect(css).toMatch(/var\(--accent-bg\)/);

  const outside = without(
    without(css, /@media[^{]*prefers-reduced-motion\s*:\s*no-preference[^{]*\{/),
    /@keyframes[^{]*\{/,
  );
  expect(outside).not.toMatch(/(?:^|[;{\s])(?:animation|transition)(?:-[\w-]+)?\s*:\s*(?!none\b)/);
  expect(outside).not.toMatch(/@media[^{]*prefers-reduced-motion\s*:\s*no-preference/);
});
