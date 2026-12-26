// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const css: string = readFileSync(
  new URL("../../../src/viewer/code/changes/changes.css", import.meta.url),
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

test("change_column_sticks_beside_the_gutter", () => {
  const column = rule(".code-change");
  expect(column.position).toBe("sticky");
  expect(column.left).toMatch(/var\(--gutter-digits\)/);
  expect(column.background).toBe("var(--bg)");
  expect(rule(".code-line.diff-add .code-change").background).toBe("var(--add-bg)");
  expect(rule(".code-line.diff-del .code-change").background).toBe("var(--del-bg)");
});
