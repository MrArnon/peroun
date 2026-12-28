// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const read = (path: string): string =>
  readFileSync(new URL(`../../src/${path}`, import.meta.url), "utf8").replace(
    /\/\*[\s\S]*?\*\//g,
    "",
  );

const rule = (css: string, selector: string): string =>
  [...css.matchAll(/([^{};]+)\{([^{}]*)\}/g)]
    .filter(([, selectors]) => selectors.split(",").some((s) => s.trim() === selector))
    .map(([, , body]) => body)
    .join(";");

const value = (body: string, prop: string): string | undefined =>
  [...body.matchAll(/([\w-]+)\s*:\s*([^;]+)/g)]
    .filter((m) => m[1] === prop)
    .map((m) => m[2].trim())
    .pop();

test("a_focused_divider_looks_different_from_a_hovered_one", () => {
  const body = rule(read("workspace/panes.css"), ".pane-divider:focus-visible::before");
  const width = value(body, "width");
  expect(width).toBeDefined();
  expect(width).not.toBe("1px");
});

test("the_empty_menu_line_has_no_button_chrome", () => {
  const body = rule(
    read("chat/composer-extras.css"),
    '.mode-list [role="menuitem"][aria-disabled="true"]',
  );
  expect(value(body, "background")).toBe("transparent");
  expect(value(body, "border")).toBe("0");
  expect(value(body, "cursor")).toBe("default");
  expect(value(body, "color")).toBe("var(--muted-fg)");
});

test("tasks_bar_and_tree_drag_use_tokens", () => {
  const bar = rule(read("chat/tasks/tasks.css"), ".tasks-bar");
  for (const prop of ["gap", "margin", "font-size"]) {
    expect(value(bar, prop), prop).not.toMatch(/\d+px/);
  }
  const drag = rule(read("workspace/treeDrag/treeDrag.css"), ".tree-drag");
  expect(value(drag, "border-radius")).toBe("var(--radius-control)");
});
