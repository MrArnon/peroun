// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { afterEach, expect, test } from "vitest";
import { type CssRule, last, matched, parseCss, zeroSpecificity } from "./cssRules";

const read = (path: string): string =>
  readFileSync(new URL(`../../src/${path}`, import.meta.url), "utf8");

const rules: CssRule[] = parseCss(read("ui/controls.css"));

const CONTROLS: Record<string, string> = {
  button: '<button type="button">Fake</button>',
  "input without a type": "<input>",
  "text input": '<input type="text">',
  "search input": '<input type="search">',
  select: "<select><option>Fake</option></select>",
  textarea: "<textarea></textarea>",
};

function make(html: string): HTMLElement {
  const host = document.createElement("div");
  host.innerHTML = html;
  document.body.append(host);
  return host.firstElementChild as HTMLElement;
}

const tokens = (value: string | undefined) => (value ?? "").split(" ");

afterEach(() => {
  document.body.innerHTML = "";
});

test("controls_have_the_app_rules", () => {
  expect(read("main.tsx")).toMatch(/import\s+["']\.\/ui\/controls\.css["']/);
  expect(rules.length).toBeGreaterThan(0);
  for (const rule of rules) {
    for (const selector of rule.selectors) {
      expect(zeroSpecificity(selector), `zero specificity: ${selector}`).toBe(true);
    }
  }

  for (const [name, html] of Object.entries(CONTROLS)) {
    const el = make(html);
    const rest = matched(rules, el);
    expect(last(rest, ["font"]), `${name} font`).toBe("inherit");
    expect(tokens(last(rest, ["border", "border-width"])), `${name} border width`).toContain("1px");
    expect(tokens(last(rest, ["border", "border-style"])), `${name} border style`).toContain(
      "solid",
    );
    expect(tokens(last(rest, ["border", "border-color"])), `${name} border colour`).toContain(
      "var(--border-strong)",
    );
    expect(last(rest, ["border-radius"]), `${name} radius`).toBe("var(--radius-control)");
    expect(last(rest, ["padding"]), `${name} padding`).toBe("2px var(--space-2)");
    expect(last(rest, ["background", "background-color"]), `${name} background`).toBeUndefined();
    expect(last(rest, ["color"]), `${name} text colour`).toBeUndefined();

    const hover = matched(rules, el, "hover");
    expect(tokens(last(hover, ["border", "border-color"])), `${name} hover`).toContain(
      "var(--accent-bg)",
    );

    const focus = matched(rules, el, "focus");
    expect(last(focus, ["outline", "outline-color", "box-shadow"]), `${name} focus`).toMatch(
      /var\(--focus[\w-]*\)/,
    );

    el.setAttribute("disabled", "");
    const off = matched(rules, el);
    expect(last(off, ["background", "background-color"]), `${name} disabled bg`).toContain(
      "var(--disabled-bg)",
    );
    expect(last(off, ["color"]), `${name} disabled text`).toContain("var(--disabled-fg)");
    expect(last(off, ["cursor"]), `${name} disabled cursor`).toBe("default");
  }

  for (const type of ["checkbox", "radio", "range"]) {
    const el = make(`<input type="${type}">`);
    expect(matched(rules, el), `${type} keeps its own look`).toEqual([]);
  }
});

test("aria_disabled_looks_disabled", () => {
  const el = make('<button type="button" aria-disabled="true">Fake</button>');
  const off = matched(rules, el);
  expect(last(off, ["background", "background-color"])).toContain("var(--disabled-bg)");
  expect(last(off, ["color"])).toContain("var(--disabled-fg)");
  expect(last(off, ["cursor"])).toBe("default");

  el.setAttribute("aria-disabled", "false");
  const on = matched(rules, el);
  expect(last(on, ["background", "background-color"])).toBeUndefined();
  expect(last(on, ["cursor"])).not.toBe("default");
});
