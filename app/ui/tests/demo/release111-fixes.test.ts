// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const read = (path: string): string =>
  readFileSync(new URL(`../../src/${path}`, import.meta.url), "utf8").replace(
    /\/\*[\s\S]*?\*\//g,
    "",
  );

// The declarations of `selector` inside the first media query on the window's width.
function narrow(css: string, selector: string): Record<string, string> | undefined {
  const query = css.match(/@media \(max-width: (\d+)px\) \{([\s\S]*?\})\s*\}/);
  if (!query || Number(query[1]) < 1000) return undefined;
  const out: Record<string, string> = {};
  for (const rule of query[2].matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    if (!rule[1].split(",").some((s) => s.trim() === selector)) continue;
    for (const d of rule[2].split(";")) {
      const [prop, value] = d.split(":").map((s) => s.trim());
      if (prop && value) out[prop] = value;
    }
  }
  return out;
}

// At 900×700 the guide's 380 px at the top right covered the paste prompt of a new sign-in tab.
test("a narrow window's guide sits low, clear of the terminal's first lines", () => {
  const rules = narrow(read("profiles/signInGuide.css"), ".sign-in-guide");
  expect(rules?.top).toBe("auto");
  expect(rules?.bottom).toBe("var(--space-6)");
});
