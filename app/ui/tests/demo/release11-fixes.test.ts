// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const read = (path: string): string =>
  readFileSync(new URL(`../../src/${path}`, import.meta.url), "utf8").replace(
    /\/\*[\s\S]*?\*\//g,
    "",
  );

// The declarations of `selector` inside the narrow panes' container query.
function narrow(css: string, selector: string, prop: string): string | undefined {
  const query = css.match(/@container \(max-width: 400px\) \{([\s\S]*)\}\s*$/);
  if (!query) return undefined;
  let found: string | undefined;
  for (const rule of query[1].matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    if (!rule[1].split(",").some((s) => s.trim() === selector)) continue;
    const m = rule[2].match(new RegExp(`(?:^|;)\\s*${prop}\\s*:\\s*([^;]+)`));
    if (m) found = m[1].trim();
  }
  return found;
}

// Four panes at 900 px are 130 px each: a title that kept its width pushed the actions 4 px past.
test("a narrow pane's title gives way to the header's actions", () => {
  expect(
    narrow(read("workspace/chat-actions.css"), ".chat-header .chat-title", "flex-shrink"),
  ).toBe("1");
});
