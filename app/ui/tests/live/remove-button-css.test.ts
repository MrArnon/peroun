// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const css: string = readFileSync(new URL("../../src/App.css", import.meta.url), "utf8").replace(
  /\/\*[\s\S]*?\*\//g,
  "",
);

test("remove_button_shares_icon_button_rule", () => {
  const rules = [...css.matchAll(/([^{}]+)\{([^}]*)\}/g)].filter(([, sel]) =>
    /(^|[\s,])\.icon-button(?![\w-])/.test(sel),
  );
  expect(rules.length).toBeGreaterThan(0);
  const body = rules.map(([, , b]) => b).join(";");
  expect(body).toMatch(/(?:width|height|min-width)\s*:\s*16px/);
});
