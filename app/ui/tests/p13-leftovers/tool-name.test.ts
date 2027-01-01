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

const rule = (selector: string): Record<string, string> =>
  Object.assign(
    {},
    ...blocks()
      .filter((b) => b.selectors.includes(selector))
      .map((b) => b.decls),
  );

const toolCard = (): string =>
  readFileSync(fileURLToPath(new URL("../../src/chat/tool-card.css", import.meta.url)), "utf8");

test("tool_names_keep_a_floor", () => {
  const own = [...toolCard().matchAll(/([^{}@]+)\{([^{}]*)\}/g)].filter((m) =>
    m[1].split(",").some((s) => s.trim() === ".tool-name"),
  );
  expect(
    own.some((m) => /(^|;)\s*min-width\s*:/.test(m[2])),
    "tool-card.css",
  ).toBe(true);

  const name = rule(".tool-name");
  expect(name["min-width"]?.replace(/\s+/g, "")).toBe("min(4ch,100%)");
  expect(name).toMatchObject({
    overflow: "hidden",
    "text-overflow": "ellipsis",
    "white-space": "nowrap",
  });
  const floor = rule(".tool-row > .tool-summary:not(.tool-counts)")["min-width"] ?? "0";
  expect(floor).toMatch(/\dch/);
});
