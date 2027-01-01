// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

const read = (path: string): string =>
  readFileSync(fileURLToPath(new URL(`../../src/${path}`, import.meta.url)), "utf8").replace(
    /\/\*[\s\S]*?\*\//g,
    "",
  );

// Drops every var(...) call with its fallbacks, so only values outside var( are left.
const withoutVars = (value: string): string => {
  let out = "";
  for (let i = 0; i < value.length; i++) {
    if (!value.startsWith("var(", i)) {
      out += value[i];
      continue;
    }
    let depth = 0;
    for (i += 3; i < value.length; i++) {
      if (value[i] === "(") depth++;
      else if (value[i] === ")" && --depth === 0) break;
    }
  }
  return out;
};

const RAW = /#[0-9a-f]{3,8}\b|\brgba?\(|\bhsla?\(/i;

const rules = (css: string) =>
  [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map(([, selector, body]) => ({
    selector: selector.trim(),
    body,
  }));

const declarations = (body: string) =>
  body
    .split(";")
    .map((d) => d.trim())
    .filter((d) => d.includes(":"));

const expectNoRawColour = (where: string, picked: { selector: string; body: string }[]) => {
  for (const { selector, body } of picked) {
    for (const decl of declarations(body)) {
      const value = decl.slice(decl.indexOf(":") + 1);
      expect(withoutVars(value), `${where} ${selector} { ${decl} }`).not.toMatch(RAW);
    }
  }
};

test("node_panel_css_uses_tokens_only", () => {
  const picked = rules(read("workspace/node-panel.css"));
  expect(picked.length, "node-panel.css holds rules").toBeGreaterThan(0);
  expectNoRawColour("node-panel.css", picked);
});

test("the_new_app_css_rules_use_tokens_only", () => {
  const picked = rules(read("App.css")).filter(({ selector }) =>
    /\.status-awake\b|\.group-toggle(?![\w-])[^,{]*::before/.test(selector),
  );
  expect(
    picked.some(({ selector }) => selector.includes(".status-awake")),
    "the indicator has rules in App.css",
  ).toBe(true);
  expectNoRawColour("App.css", picked);
});
