import { cleanup } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { notebookRead } from "../../src/viewer/viewerApi";
import { code, mount, notebook, textHost, tinted } from "../notebook-viewer/helpers";
import { resetList } from "../notebook-viewer/mocks";
import { ansiTokens, commonAncestor, injectNotebookCss, span, textHosts, varName } from "./helpers";

vi.mock("../../src/viewer/viewerApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/viewerApi")>()),
  notebookRead: vi.fn(),
}));
vi.mock("../../src/viewer/tokens/CodeBlock", async () => ({
  CodeBlock: (await import("../notebook-viewer/mocks")).CodeBlockMock,
}));
vi.mock("react-virtuoso", async () => ({
  Virtuoso: (await import("../notebook-viewer/mocks")).FakeVirtuoso,
}));

let style: HTMLStyleElement | null = null;
let values: HTMLStyleElement | null = null;
const fakeValue = (i: number) => `rgb(11, 22, ${33 + i})`;

// A computed colour names its token directly, or resolves to the token's fake value.
function tokenOf(value: string): string | null {
  const named = varName(value);
  if (named) return named;
  const i = ansiTokens().findIndex((_, n) => fakeValue(n) === value.trim());
  return i < 0 ? null : (ansiTokens()[i] ?? null);
}

beforeEach(() => {
  resetList();
  vi.mocked(notebookRead).mockReset();
  style = injectNotebookCss();
  values = document.createElement("style");
  values.textContent = `:root { ${ansiTokens()
    .map((name, i) => `${name}: ${fakeValue(i)};`)
    .join(" ")} }`;
  document.head.appendChild(values);
});
afterEach(() => {
  cleanup();
  style?.remove();
  values?.remove();
});

function host(root: Element, text: string): HTMLElement {
  const hosts = textHosts(root, text);
  expect(hosts).toHaveLength(1);
  return hosts[0];
}

function ansiClasses(el: Element): string[] {
  return [...el.classList].filter((c) => c.startsWith("ansi-")).sort();
}

test("coloured_spans_use_the_ansi_tokens", async () => {
  const tokens = ansiTokens();
  expect(tokens).toHaveLength(16);
  const spans = [
    span("fake-red ", { fg: 1 }),
    span("fake-plain ", {}),
    span("fake-styled", { fg: 12, bg: 4, bold: true, italic: true, underline: true }),
  ];
  const errSpans = [span("fake-err-green ", { fg: 2 }), span("fake-err-plain")];
  const { articles } = await mount(
    notebook([
      code([
        { kind: "text", stream: "stdout", text: spans.map((s) => s.text).join(""), spans },
        {
          kind: "text",
          stream: "stderr",
          text: errSpans.map((s) => s.text).join(""),
          spans: errSpans,
        },
      ]),
    ]),
  );
  const cell = articles[0];

  const red = host(cell, "fake-red");
  expect(red.tagName).toBe("SPAN");
  expect(red.textContent).toBe("fake-red ");
  expect(ansiClasses(red)).toEqual(["ansi-fg-1"]);
  expect(tokenOf(getComputedStyle(red).color)).toBe(tokens[1]);

  const plain = host(cell, "fake-plain");
  expect(plain.tagName).toBe("SPAN");
  expect(plain.textContent).toBe("fake-plain ");
  expect(ansiClasses(plain)).toEqual([]);

  const styled = host(cell, "fake-styled");
  expect(styled.tagName).toBe("SPAN");
  expect(styled.textContent).toBe("fake-styled");
  expect(ansiClasses(styled)).toEqual(
    ["ansi-bg-4", "ansi-bold", "ansi-fg-12", "ansi-italic", "ansi-underline"].sort(),
  );
  const computed = getComputedStyle(styled);
  expect(tokenOf(computed.color)).toBe(tokens[12]);
  const background =
    computed.getPropertyValue("background-color") || computed.getPropertyValue("background");
  expect(tokenOf(background)).toBe(tokens[4]);
  expect(commonAncestor(red, styled)?.closest("pre")).not.toBeNull();

  const green = host(cell, "fake-err-green");
  expect(ansiClasses(green)).toEqual(["ansi-fg-2"]);
  expect(tokenOf(getComputedStyle(green).color)).toBe(tokens[2]);
  expect(tinted(green, cell)).toBe(true);
  expect(tinted(host(cell, "fake-err-plain"), cell)).toBe(true);
  expect(tinted(red, cell)).toBe(false);
});

function ownLine(entries: string[][], cell: Element) {
  const hosts = entries.map((parts) => parts.map((part) => host(cell, part)));
  const pre = hosts[0][0].closest("pre");
  const lines = (pre?.textContent ?? "").split(/\r?\n/);
  hosts.forEach((parts, i) => {
    const whole = entries[i].join("");
    if (lines.includes(whole)) return;
    const line = parts.reduce<Element | null>(
      (a, b) => (a ? commonAncestor(a, b) : null),
      parts[0],
    );
    expect(line?.textContent?.replace(/\r?\n$/, "")).toBe(whole);
  });
}

test("tracebacks_are_coloured", async () => {
  const first = [span("fake-tb-a1", { fg: 1 }), span("fake-tb-a2", { fg: 3, bold: true })];
  const second = [span("fake-tb-b1", { fg: 4, underline: true })];
  const { articles } = await mount(
    notebook([
      code([
        {
          kind: "error",
          name: "FakeError",
          value: "fake value",
          traceback: ["fake-tb-a1fake-tb-a2", "fake-tb-b1"],
          tracebackSpans: [first, second],
        },
      ]),
    ]),
  );
  const cell = articles[0];
  const a1 = host(cell, "fake-tb-a1");
  const a2 = host(cell, "fake-tb-a2");
  const b1 = host(cell, "fake-tb-b1");
  expect(ansiClasses(a1)).toEqual(["ansi-fg-1"]);
  expect(ansiClasses(a2)).toEqual(["ansi-bold", "ansi-fg-3"]);
  expect(ansiClasses(b1)).toEqual(["ansi-fg-4", "ansi-underline"]);
  for (const el of [a1, a2, b1]) {
    expect(el.tagName).toBe("SPAN");
    expect(el.closest("pre")).not.toBeNull();
    expect(tinted(el, cell)).toBe(true);
  }
  ownLine([["fake-tb-a1", "fake-tb-a2"], ["fake-tb-b1"]], cell);
});

test("plain_text_without_spans", async () => {
  const { articles } = await mount(
    notebook([
      code([
        { kind: "text", stream: "stdout", text: "fake plain stdout line\n", spans: null },
        { kind: "text", stream: "stderr", text: "fake plain stderr line\n", spans: null },
        {
          kind: "error",
          name: "FakeError",
          value: "fake value",
          traceback: ["fake plain trace one", "fake plain trace two"],
          tracebackSpans: null,
        },
      ]),
    ]),
  );
  const cell = articles[0];
  expect(cell.querySelector('[class*="ansi-"]')).toBeNull();
  for (const text of ["fake plain stdout line", "fake plain stderr line", "fake plain trace one"]) {
    expect(textHosts(cell, text)).toHaveLength(1);
    expect(textHost(cell, text)?.closest("pre")).not.toBeNull();
  }
  expect(tinted(textHost(cell, "fake plain stderr line") as HTMLElement, cell)).toBe(true);
  expect(tinted(textHost(cell, "fake plain stdout line") as HTMLElement, cell)).toBe(false);
  expect(tinted(textHost(cell, "fake plain trace two") as HTMLElement, cell)).toBe(true);
});
