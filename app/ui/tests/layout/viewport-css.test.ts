// @ts-expect-error the UI's types leave out Node.js
import { readdirSync, readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

// Vitest turns imported CSS into an empty module, so the files are read as text.
const srcUrl = import.meta.url.replace(/tests\/layout\/viewport-css\.test\.ts$/, "src/");
const srcDir: string = fileURLToPath(srcUrl);

function readCss(path: string): string {
  return readFileSync(path, "utf8").replace(/\r\n?/g, "\n");
}

const css = readCss(`${srcDir}App.css`).replace(/\/\*[\s\S]*?\*\//g, "");

function bodies(selector: string): string[] {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const found = [...css.matchAll(new RegExp(`(?:^|\\n)${escaped} \\{([^}]*)\\}`, "g"))].map(
    (m: RegExpMatchArray) => m[1],
  );
  if (found.length === 0) throw new Error(`no rule for ${JSON.stringify(selector)}`);
  return found;
}

function declarations(body: string): [string, string][] {
  return body
    .split(";")
    .map((d: string) => {
      const at = d.indexOf(":");
      return at < 0 ? ["", ""] : [d.slice(0, at).trim(), d.slice(at + 1).trim()];
    })
    .filter((d: string[]) => d[0] !== "") as [string, string][];
}

function rule(selector: string): Record<string, string> {
  return Object.fromEntries(bodies(selector).flatMap(declarations));
}

function cssFiles(dir: string): string[] {
  const out: string[] = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = `${dir.replace(/\/$/, "")}/${entry.name}`;
    if (entry.isDirectory()) out.push(...cssFiles(path));
    else if (entry.name.endsWith(".css")) out.push(path);
  }
  return out;
}

test("page_is_locked_to_the_viewport", () => {
  expect(rule("html,\nbody,\n#root")).toMatchObject({
    height: "100%",
    overflow: "hidden",
    "overscroll-behavior": "none",
  });
  expect(rule("body")).toMatchObject({ margin: "0" });
});

test("app_fills_its_root", () => {
  expect(rule(".app")).toMatchObject({ height: "100%", overflow: "hidden" });
  const heights = bodies(".app")
    .flatMap(declarations)
    .filter(([name]) => name === "height")
    .map(([, value]) => value);
  expect(heights).not.toContain("100vh");
});

test("no_viewport_heights", () => {
  const files = cssFiles(srcDir);
  expect(files.some((f: string) => f.endsWith("/App.css"))).toBe(true);
  const offending = files.filter((f: string) => /(?<![\d.])100[ds]?vh\b/.test(readCss(f)));
  expect(offending).toEqual([]);
});

test("main_column_can_shrink", () => {
  expect(rule(".app main")).toMatchObject({ "min-height": "0", "min-width": "0" });
  expect(rule(".app")["grid-template-columns"]).toMatch(/minmax\(0,\s*1fr\)$/);
});
