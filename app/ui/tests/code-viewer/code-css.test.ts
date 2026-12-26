// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const css: string = readFileSync(
  new URL("../../src/viewer/code/code.css", import.meta.url),
  "utf8",
);

function rule(selector: string): Record<string, string> {
  const at = css.indexOf(`${selector} {`);
  if (at < 0) throw new Error(`no rule ${selector}`);
  const body = css.slice(css.indexOf("{", at) + 1, css.indexOf("}", at));
  const out: Record<string, string> = {};
  for (const m of body.matchAll(/([\w-]+)\s*:\s*([^;]+);/g)) out[m[1]] = m[2].trim();
  return out;
}

// Each foreground must sit on the background it was designed for.
test("load_error_uses_a_designed_pair", () => {
  const error = rule(".code-error");
  expect(error.color).toBe("var(--alert-fg)");
  expect(error.background).toBe("var(--alert-bg)");
});

test("find_marks_use_the_warn_pair_over_syntax_colours", () => {
  const mark = rule(".code-text mark[data-find]");
  expect(mark.background).toBe("var(--warn-bg)");
  expect(mark.color).toBe("var(--warn-fg)");
  expect(rule(".code-text mark[data-find] :is(.tok, .text-control)").color).toBe("inherit");
  expect(rule(".code-text mark[data-current]").outline).toMatch(/var\(--fg\)/);
});
