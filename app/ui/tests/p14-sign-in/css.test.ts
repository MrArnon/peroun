// @ts-expect-error the UI's types leave out Node.js
import { readdirSync, readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { cleanup, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { installMatchMedia } from "../theme/harness";
import { CHOOSER, flush, mount, openChooser, resetAll } from "./harness";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () => (await import("./harness")).accountApiMock());
vi.mock("../../src/agents/agentsApi", async () => (await import("./harness")).agentsApiMock());

const SRC: string = fileURLToPath(new URL("../../src/", import.meta.url));
const read = (relative: string): string =>
  (readFileSync(SRC + relative, "utf8") as string).replace(/\/\*[\s\S]*?\*\//g, "");

const FILES = ["profiles/signInChooser.css", "profiles/account.css", "profiles/signInGuide.css"];

const NAMED = [
  "black",
  "white",
  "red",
  "green",
  "blue",
  "yellow",
  "orange",
  "purple",
  "pink",
  "gray",
  "grey",
  "silver",
  "navy",
  "teal",
  "maroon",
  "buttonface",
  "buttontext",
  "buttonborder",
  "canvas",
  "canvastext",
  "field",
  "fieldtext",
  "graytext",
  "highlight",
  "highlighttext",
  "accentcolor",
  "accentcolortext",
];
const COLOUR_PROP = /color|background|border|outline|shadow|fill|stroke|caret|accent|decoration/;
const LITERAL_FN = /(?:^|[^\w-])(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch|color)\(/i;
const HEX = /#[0-9a-f]{3,8}(?![\w-])/i;

function declarations(css: string): [string, string][] {
  return css
    .replace(/[{}]/g, ";")
    .split(";")
    .map((d) => d.trim())
    .filter((d) => /^-{0,2}[\w-]+\s*:/.test(d) && !d.startsWith("@"))
    .map((d) => {
      const at = d.indexOf(":");
      return [d.slice(0, at).trim().toLowerCase(), d.slice(at + 1).trim()];
    });
}

function literalColour(prop: string, value: string): boolean {
  if (HEX.test(value) || LITERAL_FN.test(value)) return true;
  if (!COLOUR_PROP.test(prop) && !prop.startsWith("--")) return false;
  const words = value.toLowerCase().split(/[\s,()/]+/);
  return words.some((w) => NAMED.includes(w));
}

const ownNames = (css: string) => new Set([...css.matchAll(/(--[\w-]+)\s*:/g)].map((m) => m[1]));
const used = (css: string) => [...css.matchAll(/var\(\s*(--[\w-]+)/g)].map((m) => m[1]);

function tokensDefinedElsewhere(): Set<string> {
  const names = new Set<string>();
  const files = (readdirSync(SRC, { recursive: true }) as string[])
    .map((f) => f.replace(/\\/g, "/"))
    .filter((f) => f.endsWith(".css") && !FILES.includes(f));
  for (const file of files) for (const name of ownNames(read(file))) names.add(name);
  return names;
}

function tokens(body: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const m of body.matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)) out[m[1]] = m[2].trim();
  return out;
}

afterEach(async () => {
  await flush();
  cleanup();
  delete document.documentElement.dataset.theme;
  vi.restoreAllMocks();
});

test("the_new_css_uses_tokens_only", () => {
  const defined = tokensDefinedElsewhere();
  for (const file of FILES) {
    const css = read(file);
    expect(css.trim().length, `${file} has rules`).toBeGreaterThan(0);
    const literal = declarations(css).filter(([prop, value]) => literalColour(prop, value));
    expect(literal, file).toEqual([]);
    const own = ownNames(css);
    const unknown = used(css).filter((name) => !defined.has(name) && !own.has(name));
    expect(unknown, file).toEqual([]);
  }
  const chooser = used(read("profiles/signInChooser.css"));
  expect(chooser, "kind, state and Not offered lines").toContain("--muted-fg");
  expect(chooser, "the entries' focus ring").toContain("--focus");
});

test("the_chooser_uses_tokens_in_both_themes", async () => {
  const app = read("App.css");
  const light = tokens(app.match(/(?:^|\})\s*:root\s*\{([^}]*)\}/)?.[1] ?? "");
  const dark = {
    ...light,
    ...tokens(app.match(/:root\[data-theme="dark"\]\s*\{([^}]*)\}/)?.[1] ?? ""),
  };
  const css = read("profiles/signInChooser.css");
  const own = ownNames(css);
  for (const name of used(css).filter((n) => !own.has(n))) {
    expect(light, `${name} in the light theme`).toHaveProperty(name);
    expect(dark, `${name} in the dark theme`).toHaveProperty(name);
  }
  for (const theme of ["light", "dark"] as const) {
    resetAll();
    installMatchMedia(theme === "dark");
    document.documentElement.dataset.theme = theme;
    await mount({ connection: "inherit", place: "row" });
    const { dialog } = await openChooser();
    expect(dialog, theme).toHaveAccessibleName(CHOOSER);
    const styled = [dialog, ...Array.from(dialog.querySelectorAll("*"))].filter((el) =>
      el.getAttribute("class"),
    );
    expect(styled.length, `${theme}: the chooser carries its classes`).toBeGreaterThan(0);
    const inline = [dialog, ...Array.from(dialog.querySelectorAll("[style]"))]
      .map((el) => el.getAttribute("style") ?? "")
      .filter((style) => HEX.test(style) || LITERAL_FN.test(style));
    expect(inline, `${theme}: no literal colour inline`).toEqual([]);
    cleanup();
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  }
});
