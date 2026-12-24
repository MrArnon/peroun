// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const css: string = readFileSync(
  new URL("../../src/chat/stream.css", import.meta.url),
  "utf8",
).replace(/\/\*[\s\S]*?\*\//g, "");

const MOTION_OK = /@media[^{]*prefers-reduced-motion\s*:\s*no-preference[^{]*\{/g;

function blockAt(open: number): { body: string; end: number } {
  let depth = 0;
  for (let i = open; i < css.length; i++) {
    if (css[i] === "{") depth++;
    else if (css[i] === "}") {
      depth--;
      if (depth === 0) return { body: css.slice(open + 1, i), end: i + 1 };
    }
  }
  throw new Error("unbalanced braces in stream.css");
}

function split(): { inside: string; outside: string } {
  let inside = "";
  let outside = "";
  let from = 0;
  for (const m of css.matchAll(MOTION_OK)) {
    const at = m.index ?? 0;
    const { body, end } = blockAt(at + m[0].length - 1);
    outside += css.slice(from, at);
    inside += body;
    from = end;
  }
  outside += css.slice(from);
  return { inside, outside };
}

function declarations(source: string, className: string): string {
  const named = new RegExp(`\\.${className}(?![\\w-])`);
  const bodies = [...source.matchAll(/([^{}]+)\{([^{}]*)\}/g)]
    .filter((m) => named.test(m[1] ?? ""))
    .map((m) => m[2] ?? "");
  if (bodies.length === 0) throw new Error(`no .${className} rule`);
  return bodies.join(";");
}

test("stream_css_uses_only_tokens", () => {
  expect(css).not.toMatch(/#[0-9a-fA-F]{3,8}\b/);
  expect(css).not.toMatch(/\b(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch|color-mix)\(/);
  for (const m of css.matchAll(
    /(?:^|[;{\s])((?:background-)?color|border-color|fill)\s*:\s*([^;}]+)/g,
  )) {
    expect(m[2]?.trim(), m[0]).toMatch(/^(?:var\(--[\w-]+\)|currentColor|transparent|inherit)$/);
  }
});

test("stream_css_animates_only_without_reduced_motion", () => {
  const { inside, outside } = split();
  expect(inside).toMatch(/animation(?:-name)?\s*:/);
  expect(outside).not.toMatch(/animation(?:-name)?\s*:/);
});

test("thinking_preview_is_one_muted_line", () => {
  const body = declarations(split().outside, "thinking-preview");
  expect(body).toMatch(/white-space\s*:\s*nowrap/);
  expect(body).toMatch(/overflow\s*:\s*hidden/);
  expect(body).toMatch(/text-overflow\s*:\s*ellipsis/);
  expect(body).toMatch(/(?:^|[;\s])color\s*:\s*var\(--muted-fg\)/);
});
