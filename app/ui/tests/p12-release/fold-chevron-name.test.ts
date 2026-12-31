// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

// Vitest turns imported CSS into an empty module, so the file is read as text.
const css = readFileSync(fileURLToPath(new URL("../../src/App.css", import.meta.url)), "utf8");

const lastContent = (selector: string) => {
  const esc = selector.replace(/[[\]().*+?^$|\\]/g, "\\$&");
  const rules = [...css.matchAll(new RegExp(`(?:^|\\n)${esc}\\s*\\{([^}]*)\\}`, "g"))];
  const decl = rules.at(-1)?.[1].match(/content:\s*([^;]+);/);
  return decl?.[1].trim();
};

test("the_fold_chevrons_stay_out_of_the_headings_names", () => {
  expect(lastContent(".settings-fold-toggle::before")).toBe('"▾ " / ""');
  expect(lastContent('.settings-fold-toggle[aria-expanded="false"]::before')).toBe('"▸ " / ""');
});

test("the_fold_chevrons_keep_a_plain_fallback_for_older_engines", () => {
  expect(css).toMatch(/\.settings-fold-toggle::before\s*\{\s*content:\s*"▾ ";/);
  expect(css).toMatch(
    /\.settings-fold-toggle\[aria-expanded="false"\]::before\s*\{\s*content:\s*"▸ ";/,
  );
});
