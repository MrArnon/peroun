// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const read = (path: string): string =>
  readFileSync(new URL(`../../src/${path}`, import.meta.url), "utf8").replace(
    /\/\*[\s\S]*?\*\//g,
    "",
  );

// The last declaration of `prop` in a rule whose selector list names `selector`.
function declared(css: string, selector: string, prop: string): string | undefined {
  let found: string | undefined;
  for (const rule of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    if (
      !rule[1]
        .split(",")
        .map((s) => s.trim())
        .includes(selector)
    )
      continue;
    const m = rule[2].match(new RegExp(`(?:^|;)\\s*${prop}\\s*:\\s*([^;]+)`));
    if (m) found = m[1].trim();
  }
  return found;
}

// Wrapped, the placeholder made the box of a narrow pane taller than its neighbour's.
test("the message box placeholder stays on one line", () => {
  const css = read("chat/composer-extras.css");
  const at = ".composer textarea::placeholder";
  expect(declared(css, at, "white-space")).toBe("nowrap");
  expect(declared(css, at, "overflow")).toBe("hidden");
  expect(declared(css, at, "text-overflow")).toBe("ellipsis");
});

test("a squeezed pill cuts its icons instead of drawing them past its border", () => {
  expect(declared(read("chat/composer-extras.css"), ".composer-pills .mode-pill", "overflow")).toBe(
    "hidden",
  );
});

// A flex item drops its leading space, so the chip read "fixture-sweep· 3 s".
test("a task chip keeps the space before its time", () => {
  expect(declared(read("chat/tasks/tasks.css"), ".task-chip-time", "white-space")).toBe("pre");
});

test("the tree drag's label stands out from the message box under it", () => {
  const css = read("workspace/treeDrag/treeDrag.css");
  expect(declared(css, ".tree-drag", "border")).toBe("1px solid var(--border-strong)");
  expect(declared(css, ".tree-drag", "background")).toBe("var(--overlay-bg)");
  expect(declared(css, ".tree-drag", "box-shadow")).toMatch(/var\(--overlay\)/);
});

test("a nested repository's note gives way before its name", () => {
  const css = read("explorer/explorer.css");
  const flex = declared(css, ".explorer-repo-note", "flex")?.split(/\s+/) ?? [];
  const nameFlex = declared(css, ".explorer-name", "flex")?.split(/\s+/) ?? [];
  expect(Number(flex[1])).toBeGreaterThan(Number(nameFlex[1]) * 100);
  expect(declared(css, ".explorer-repo-note", "min-width")).toBe("0");
  expect(declared(css, ".explorer-repo-note", "overflow")).toBe("hidden");
  expect(declared(css, ".explorer-repo-note", "text-overflow")).toBe("ellipsis");
});

test("the transcript's two buttons keep a gap", () => {
  const css = read("App.css");
  expect(declared(css, ".transcript-header", "display")).toBe("flex");
  expect(declared(css, ".transcript-header", "gap")).toBe("var(--space-2)");
});

// At 16 px the warning made its line 3 px taller than a line without it.
test("the context line keeps its height when the warning shows", () => {
  const css = read("chat/context-bar.css");
  expect(declared(css, ".context-label svg", "width")).toBe("1em");
  expect(declared(css, ".context-label svg", "height")).toBe("1em");
});

// The editor theme as written, read through a stand-in for the editor library.
async function editorThemeSpec(): Promise<Record<string, Record<string, string>>> {
  const { editorTheme } = await import("../../src/editor/theme");
  let spec: Record<string, Record<string, string>> = {};
  const lib = {
    EditorView: {
      theme: (s: typeof spec) => {
        spec = s;
        return [];
      },
      decorations: { compute: () => [] },
    },
    Decoration: { mark: () => ({}) },
  };
  editorTheme(lib as never);
  return spec;
}

function themeTokens(css: string, selector: string): Record<string, string> {
  const out: Record<string, string> = {};
  const at = css.indexOf(`${selector} {`);
  const body = css.slice(at, css.indexOf("}", at));
  for (const m of body.matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)) out[m[1]] = m[2].trim();
  return out;
}

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const s = parseInt(hex.slice(i, i + 2), 16) / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

const contrast = (a: string, b: string) => {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
};

// Syntax colours on the match colour and dark text on the dark selection were unreadable.
test("search matches set their colours on the words inside them, readable in both themes", async () => {
  const spec = await editorThemeSpec();
  const match = spec[".cm-searchMatch, .cm-searchMatch *"];
  const current = spec[".cm-searchMatch-selected, .cm-searchMatch-selected *"];
  expect(match).toEqual({ backgroundColor: "var(--warn-bg)", color: "var(--warn-fg)" });
  expect(current).toEqual({ backgroundColor: "var(--accent-bg)", color: "var(--accent-fg)" });
  const app = read("App.css");
  for (const selector of [":root", ':root[data-theme="dark"]']) {
    const t = themeTokens(app, selector);
    expect(contrast(t["--warn-bg"], t["--warn-fg"]), selector).toBeGreaterThanOrEqual(4.5);
    expect(contrast(t["--accent-bg"], t["--accent-fg"]), selector).toBeGreaterThanOrEqual(4.5);
  }
});

// At 72 px a tab's attention marker was drawn past its border, under the next tab.
test("a narrow tab keeps room for its marker and close button", () => {
  const css = read("App.css");
  expect(declared(css, ".tab", "min-width")).toBe("72px");
  expect(declared(css, ".tab:has(.attention-marker)", "min-width")).toBe("calc(92px + 3ch)");
});
