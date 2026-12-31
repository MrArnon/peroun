// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const css: string = readFileSync(
  new URL("../../src/profiles/signInGuide.css", import.meta.url),
  "utf8",
).replace(/\/\*[\s\S]*?\*\//g, "");

const rule = (selector: string): string | undefined =>
  [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].find((r) =>
    r[1].split(",").some((s) => s.trim() === selector),
  )?.[2];

// The empty ended line stays a flex item for assistive tech; it must not add a second gap.
test("the_empty_ended_line_takes_back_its_gap", () => {
  const body = rule(".sign-in-guide .sign-in-guide-ended:empty");
  expect(body).toMatch(/margin-top:\s*calc\(-1 \* var\(--space-3\)\)/);
  expect(body).not.toMatch(/display:\s*none|visibility:\s*hidden/);
});
