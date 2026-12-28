// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

// App.css and the files its rules moved to.
const css: string = [
  "workspace/panes.css",
  "App.css",
  "chat/composer-extras.css",
  "chat/tool-card.css",
]
  .map((f) => readFileSync(new URL(`../../src/${f}`, import.meta.url), "utf8"))
  .join("\n")
  .replace(/\/\*[\s\S]*?\*\//g, "");

function rules(text: string): { selector: string; body: string }[] {
  const out: { selector: string; body: string }[] = [];
  let i = 0;
  while (i < text.length) {
    const open = text.indexOf("{", i);
    if (open < 0) break;
    const head = text.slice(i, open);
    const prelude = head.slice(head.lastIndexOf(";") + 1).trim();
    let depth = 0;
    let close = open;
    for (; close < text.length; close++) {
      if (text[close] === "{") depth++;
      else if (text[close] === "}" && --depth === 0) break;
    }
    const inner = text.slice(open + 1, close);
    if (prelude.startsWith("@")) out.push(...rules(inner));
    else out.push({ selector: prelude.replace(/\s+/g, " "), body: inner });
    i = close + 1;
  }
  return out;
}

test("mode_colour_on_a_pill_targets_the_mode_button_only", () => {
  const onPills = rules(css).filter(
    (r) => /\.mode-pill|\.mode-icon/.test(r.selector) && r.body.includes("--mode-"),
  );
  expect(onPills.length).toBeGreaterThan(0);
  for (const r of onPills) {
    for (const part of r.selector.split(/,(?![^(]*\))/)) {
      expect(part, r.selector).toMatch(/\.mode-pill\.permission-pill(?![\w-])/);
    }
  }
});

test("coloured_pill_has_hover_feedback", () => {
  expect(
    rules(css).some(
      (r) =>
        /\.permission-pill:hover/.test(r.selector) &&
        /\[data-mode=/.test(r.selector) &&
        r.body.includes("var(--mode-color)"),
    ),
  ).toBe(true);
});
