import { vi } from "vitest";
import type { TextContent, ViewerFile } from "../../src/api";
import type { Token } from "../../src/viewer/tokens/tokenize";
import type { KindViewProps } from "../../src/viewer/types";

export const fakeFile = (over: Partial<ViewerFile> = {}): ViewerFile => ({
  id: "fake-view-1",
  path: "/fake/project/sample.ts",
  name: "sample.ts",
  kind: "code",
  bytes: 100,
  modifiedMs: 1,
  mediaType: null,
  language: "ts",
  tooLarge: false,
  repo: null,
  relative: "sample.ts",
  quickLook: false,
  ...over,
});

export const props = (over: Partial<KindViewProps> = {}): KindViewProps => ({
  file: fakeFile(),
  line: null,
  mode: "file",
  cwd: null,
  visible: true,
  reloadKey: 0,
  openFile: vi.fn(),
  ...over,
});

export const content = (text: string, over: Partial<TextContent> = {}): TextContent => ({
  text,
  encoding: "utf-8",
  crlf: false,
  ...over,
});

export const plainTokens = (text: string): Token[][] =>
  text.split("\n").map((line) => [{ text: line, type: null }]);

export const numbered = (count: number, word = "line") =>
  Array.from({ length: count }, (_, i) => `${word} ${i + 1}`).join("\n");

export type Pending = { text: string; resolve: (lines: Token[][]) => void };

export function deferredTokenize(calls: Pending[]) {
  return (text: string) =>
    new Promise<Token[][]>((resolve) => {
      calls.push({ text, resolve });
    });
}

export function gutter(root: ParentNode, n: number): Element | null {
  const found = [...root.querySelectorAll('[aria-hidden="true"]')].filter(
    (el) => el.textContent?.trim() === String(n),
  );
  return found.at(-1) ?? null;
}

export function gutterNumbers(root: ParentNode): string[] {
  const numeric = [...root.querySelectorAll('[aria-hidden="true"]')].filter((el) =>
    /^\d+$/.test(el.textContent?.trim() ?? ""),
  );
  return numeric
    .filter((el) => !numeric.some((other) => other !== el && el.contains(other)))
    .map((el) => el.textContent?.trim() ?? "");
}

export const isMarked = (root: ParentNode, n: number) =>
  gutter(root, n)?.closest(".line-target") != null;
