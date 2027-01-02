// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

// Vitest turns imported CSS into an empty module, so the files are read as text, in load order.
const css: string = ["App.css", "chat/tool-card.css"]
  .map((f) => readFileSync(fileURLToPath(new URL(`../../src/${f}`, import.meta.url)), "utf8"))
  .join("\n")
  .replace(/\/\*[\s\S]*?\*\//g, "");

const blocks = (): { selectors: string[]; decls: Record<string, string> }[] =>
  [...css.matchAll(/([^{}@]+)\{([^{}]*)\}/g)].map((m) => ({
    selectors: m[1].split(",").map((s) => s.trim().replace(/\s+/g, " ")),
    decls: Object.fromEntries(
      m[2]
        .split(";")
        .map((d) => [d.slice(0, d.indexOf(":")).trim(), d.slice(d.indexOf(":") + 1).trim()])
        .filter((d) => d[0]),
    ),
  }));

// Every declaration for the selector, in source order, the later winning.
const rule = (selector: string): Record<string, string> =>
  Object.assign(
    {},
    ...blocks()
      .filter((b) => b.selectors.includes(selector))
      .map((b) => b.decls),
  );

test("the_tool_name_truncates_inside_its_button", () => {
  expect(rule(".tool-name")).toMatchObject({
    "min-width": "min(4ch, 100%)",
    overflow: "hidden",
    "text-overflow": "ellipsis",
    "white-space": "nowrap",
  });
  const name = rule(".tool-name");
  const flex = name.flex === "none" ? "0 0 auto" : (name.flex ?? "");
  const shrink = name["flex-shrink"] ?? /^[\d.]+\s+([\d.]+)/.exec(flex)?.[1] ?? "1";
  expect(Number(shrink)).toBeGreaterThan(0);
});

test("the_button_never_draws_past_its_own_box", () => {
  expect(rule(".tool-toggle")).toMatchObject({ "min-width": "0", overflow: "hidden" });
});

test("a_summary_shrinks_before_the_name", () => {
  expect(rule(".tool-summary")).toMatchObject({
    flex: "1 1 0",
    "max-width": "max-content",
    "min-width": "0",
    overflow: "hidden",
    "text-overflow": "ellipsis",
    "white-space": "nowrap",
  });
});

test("the_counts_and_the_status_keep_their_width", () => {
  expect(rule(".tool-counts").flex).toBe("none");
  expect(rule(".tool-status").flex).toBe("none");
});

test("the_row_is_one_flex_line", () => {
  expect(rule(".tool-row")).toMatchObject({ display: "flex", "min-width": "0" });
  expect(rule(".tool-row")["flex-wrap"] ?? "nowrap").toBe("nowrap");
});

test("no_tool_row_part_is_positioned", () => {
  const parts = /\.(tool-(row|toggle|name|summary|counts|note|status)|file-(ref|link|reveal))\b/;
  for (const b of blocks()) {
    if (!b.selectors.some((s) => parts.test(s))) continue;
    expect(b.decls.position ?? "static", b.selectors.join(", ")).toBe("static");
  }
});

test("a_summary_beside_the_button_keeps_a_floor", () => {
  const floor = rule(".tool-row > .tool-summary:not(.tool-counts)")["min-width"] ?? "0";
  expect(floor).toMatch(/\dch/);
});

test("a_narrow_pane_drops_the_counts", () => {
  const narrow =
    /@container\s*\(max-width:\s*(\d+)px\)\s*\{\s*\.tool-counts\s*\{\s*display:\s*none;?\s*\}/.exec(
      css,
    );
  expect(Number(narrow?.[1] ?? 0)).toBeGreaterThanOrEqual(240);
});

test("only_a_group_label_drops_the_bold", () => {
  const unbold = blocks().filter(
    (b) => b.decls["font-weight"] && b.selectors.some((s) => s.includes(".tool-group")),
  );
  expect(unbold.flatMap((b) => b.selectors)).toEqual([
    ".tool-group > .tool-row > .tool-toggle > .tool-name",
  ]);
});
