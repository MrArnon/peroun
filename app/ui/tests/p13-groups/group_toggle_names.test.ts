// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

// Vitest turns imported CSS into an empty module, so the file is read as text.
const css: string = readFileSync(
  fileURLToPath(new URL("../../src/App.css", import.meta.url)),
  "utf8",
).replace(/\/\*[\s\S]*?\*\//g, "");

// Every rule whose selector list names a `.group-toggle` ::before, with its last content value.
const toggleContents = () =>
  [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)]
    .map(([, selector, body]) => ({
      selector: selector.trim(),
      content: [...body.matchAll(/content:\s*([^;]+);/g)].at(-1)?.[1].trim(),
    }))
    .filter(
      ({ selector, content }) =>
        content !== undefined &&
        selector.split(",").some((s) => /\.group-toggle(?![\w-])[^,]*::before/.test(s)),
    );

test("both_group_toggle_rules_name_no_chevron", () => {
  const rules = toggleContents();
  const bySelector = new Map<string, string>();
  for (const { selector, content } of rules) bySelector.set(selector, content as string);
  expect(bySelector.size, "an open and a closed rule").toBeGreaterThanOrEqual(2);
  for (const [selector, content] of bySelector) {
    expect(content, selector).toMatch(/\/\s*""$/);
  }
  const values = [...bySelector.values()];
  expect(values).toContain('"▾ " / ""');
  expect(values).toContain('"▸ " / ""');
});
