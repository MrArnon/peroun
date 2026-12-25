// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readdirSync, readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

const root = fileURLToPath(new URL("../../../src/extensions/", import.meta.url));
const read = (rel: string): string => readFileSync(`${root}${rel}`, "utf8");

const sources = (): string[] =>
  (readdirSync(root, { recursive: true }) as string[])
    .map((p) => p.replace(/\\/g, "/"))
    .filter((p) => /\.tsx?$/.test(p) && !p.endsWith(".d.ts"));

const css: string = read("extensions.css").replace(/\/\*[\s\S]*?\*\//g, "");

const normalize = (selector: string) => selector.trim().replace(/\s+/g, " ").replace(/'/g, '"');

// Declarations of every rule whose selector list holds `selector`, later rules winning.
function rule(selector: string): Record<string, string> {
  const want = normalize(selector);
  const out: Record<string, string> = {};
  let found = false;
  for (const m of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    if (!(m[1].split(";").pop() ?? "").split(",").map(normalize).includes(want)) continue;
    found = true;
    for (const d of m[2].split(";")) {
      const at = d.indexOf(":");
      if (at < 0) continue;
      const prop = d.slice(0, at).trim();
      if (prop)
        out[prop] = d
          .slice(at + 1)
          .replace(/!important/, "")
          .trim();
    }
  }
  if (!found) throw new Error(`no rule for ${selector}`);
  return out;
}

const bg = (decls: Record<string, string>) => decls.background ?? decls["background-color"];

test("one_layer_for_every_menu", () => {
  const files = sources();
  expect(files).toContain("parts/MenuLayer.tsx");
  const portals = files.filter((f) => read(f).includes("createPortal"));
  expect(portals).toEqual(["parts/MenuLayer.tsx"]);
  const importsLayer = /from\s+["'][^"']*\/MenuLayer(\.tsx?)?["']/;
  expect(read("parts/ActionsMenu.tsx")).toMatch(importsLayer);
  expect(read("plugins/InstallMenu.tsx")).toMatch(importsLayer);
});

test("menu_is_a_vertical_list_of_items", () => {
  const layer = rule(".ext-menu-layer");
  expect(layer.position).toBe("fixed");
  expect(layer["z-index"]).toBeTruthy();
  expect(layer["min-width"]).toBe("160px");
  expect(layer.border).toBeTruthy();
  expect(bg(layer)).toBe("var(--overlay-bg)");
  expect(layer.color).toBe("var(--overlay-fg)");
  expect(layer["box-shadow"]).toBeTruthy();

  const list = rule(".ext-menu-list");
  expect(list.display).toBe("flex");
  expect(list["flex-direction"]).toBe("column");
  expect(list.position).not.toBe("absolute");

  expect(rule(".ext-menu-item")).toMatchObject({
    width: "100%",
    color: "inherit",
    font: "inherit",
    "text-align": "start",
    "white-space": "nowrap",
  });
  expect(rule(".ext-menu-item").border).toMatch(/^(0|none)$/);
  expect(bg(rule(".ext-menu-item"))).toBe("transparent");
  expect(bg(rule(".ext-menu-item:hover"))).toBe("var(--surface-2-bg)");
  expect(bg(rule(".ext-menu-item:focus"))).toBe("var(--surface-2-bg)");
  expect(rule('.ext-menu-item[aria-disabled="true"]').color).toBe("var(--disabled-fg)");

  const hint = rule(".ext-menu-hint");
  expect(hint.display).toBe("block");
  expect(hint.color).toBe("var(--muted-fg)");
});
