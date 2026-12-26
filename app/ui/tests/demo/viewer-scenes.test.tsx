import { clearMocks } from "@tauri-apps/api/mocks";
import {
  type ByRoleOptions,
  cleanup,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { installFake } from "../../src/demo/fake";
import { DEMO_STATES, sceneFor, VIEWER_STATES, type ViewerState } from "../../src/demo/scenes";
import { STEPS } from "../../src/demo/steps";
import { saveLayout } from "../../src/workspace/store";
import { type BlobUrls, stubBlobUrls, stubObservers } from "../media-viewer/helpers";
import { installMatchMedia, tauri } from "../theme/harness";

// The chat keeps the list library; the viewers' lists show their first rows, as jsdom lays out nothing.
vi.mock("react-virtuoso", async (original) => {
  const real = await original<typeof import("react-virtuoso")>();
  const { createElement, forwardRef, Fragment, useEffect, useImperativeHandle } = await import(
    "react"
  );
  type Props = {
    data?: unknown[];
    totalCount?: number;
    itemContent: (n: number) => unknown;
    rangeChanged?: (r: { startIndex: number; endIndex: number }) => void;
  };
  const Virtuoso = forwardRef<unknown, Props>((props, ref) => {
    const n = Math.min(props.totalCount ?? 0, 40);
    const { rangeChanged } = props;
    useImperativeHandle(ref, () => ({ scrollToIndex() {}, scrollTo() {}, scrollBy() {} }));
    useEffect(() => {
      if (n > 0) rangeChanged?.({ startIndex: 0, endIndex: n - 1 });
    }, [n, rangeChanged === undefined]);
    if (props.data) return createElement(real.Virtuoso as never, { ...props, ref });
    const rows = Array.from({ length: n }, (_, i) =>
      createElement(Fragment, { key: i }, props.itemContent(i) as never),
    );
    return createElement("div", null, rows);
  });
  return { ...real, Virtuoso };
});

vi.mock("../../src/viewer/pdf/library", () => {
  class PdfPasswordError extends Error {}
  const page = (n: number) => ({
    width: 600,
    height: 800,
    render: () => ({ promise: Promise.resolve(), cancel: () => {} }),
    text: async () => `Page ${n} of a fake document with the word lantern.`,
    textLayer: async (box: HTMLElement) => {
      box.textContent = `Page ${n} of a fake document with the word lantern.`;
    },
  });
  const openPdf = async () => ({ pages: 2, page: async (n: number) => page(n), destroy: () => {} });
  return { openPdf, PdfPasswordError, PDF_OPTIONS: {} };
});

type Key = { role: string; options: ByRoleOptions; text?: string | RegExp };

const KEY: Record<ViewerState, Key> = {
  "viewer-code": { role: "searchbox", options: { name: "Find in file" }, text: "2 of 5" },
  "viewer-code-changes": { role: "button", options: { name: "Hide removed lines" } },
  "viewer-diff-side": { role: "radio", options: { name: "Side by side", checked: true } },
  "viewer-diff-inline": { role: "radio", options: { name: "Inline", checked: true } },
  "viewer-table": {
    role: "columnheader",
    options: { name: /amount/ },
    text: /^Counting rows… 1,200,000 · CSV/,
  },
  "viewer-sheet": { role: "tab", options: { name: "Calc" }, text: "#DIV/0!" },
  "viewer-image": { role: "toolbar", options: { name: "card.png" } },
  "viewer-pdf": { role: "toolbar", options: { name: "PDF" }, text: "Fit width" },
  "viewer-markdown": { role: "table", options: {}, text: "Remote image not loaded" },
  "viewer-html": { role: "button", options: { name: "Source", pressed: true } },
  "viewer-notebook": {
    role: "article",
    options: { name: "Code cell 2" },
    text: "Output not shown: application/javascript",
  },
  "viewer-docx": { role: "toolbar", options: { name: "report.docx" }, text: "Fit width" },
  "viewer-pptx": {
    role: "button",
    options: { name: "Notes", expanded: true },
    text: "Synthetic speaker notes.",
  },
  "viewer-errors": {
    role: "toolbar",
    options: { name: "photo.heic" },
    text: "Too large to show here",
  },
};

const BRAND = /claude|anthropic|openai|codex|gemini|copilot|cursor/i;

const toolbars = (name: string) => screen.getAllByRole("toolbar", { name });

const STATES: Partial<Record<ViewerState, () => void>> = {
  "viewer-code-changes": () => {
    expect(document.body.textContent).toContain("Changes against the last commit: +7 −5");
  },
  "viewer-diff-side": () => {
    expect(screen.getByRole("radio", { name: "Diff" })).toBeChecked();
    expect(document.body.textContent).toContain("@@ -1,");
  },
  "viewer-table": () => {
    const head = screen.getByRole("columnheader", { name: /amount/ });
    expect(head).toHaveAttribute("aria-sort", "ascending");
  },
  "viewer-image": () => {
    expect(toolbars("chart.png")).toHaveLength(1);
    expect(screen.getAllByRole("toolbar", { name: "Image" })).toHaveLength(2);
  },
  "viewer-pdf": () => {
    expect(screen.getByRole("searchbox", { name: "Find in PDF" })).toHaveValue("lantern");
  },
  "viewer-html": () => {
    expect(toolbars("hostile.html")).toHaveLength(2);
    const frame = document.querySelector("iframe");
    expect(frame?.getAttribute("sandbox")).toBe("");
  },
  "viewer-pptx": () => {
    expect(screen.getAllByRole("article", { name: /^Slide / })).toHaveLength(3);
    expect(screen.getByText("Hidden")).toBeInTheDocument();
  },
  "viewer-errors": () => {
    expect(screen.getByText("Peroun cannot open this file here")).toBeInTheDocument();
    expect(toolbars("build.log")).toHaveLength(1);
  },
};

let urls: BlobUrls;

beforeEach(() => {
  localStorage.clear();
  installMatchMedia(false);
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  urls = stubBlobUrls();
  stubObservers();
  Element.prototype.scrollIntoView = vi.fn();
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(null);
  (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = false;
});

afterEach(() => {
  cleanup();
  clearMocks();
  urls.restore();
  vi.unstubAllGlobals();
});

test("every viewer scene is listed in the demo index", () => {
  const ids = DEMO_STATES.map((s) => s.id);
  for (const state of VIEWER_STATES) expect(ids).toContain(state);
});

test.each([...VIEWER_STATES])(
  "scene %s shows its key element",
  async (state) => {
    const scene = sceneFor(state, Date.now());
    saveLayout(scene.layout);
    installFake(scene);
    render(<App />);

    await STEPS[state]?.();

    const { role, options, text } = KEY[state];
    expect(await screen.findByRole(role, options, { timeout: 3000 })).toBeInTheDocument();
    if (text) expect((await screen.findAllByText(text)).length).toBeGreaterThan(0);
    // Panes load on their own; a slow runner may show the key element before the last one.
    await waitFor(() => STATES[state]?.());
    expect(within(document.body).queryAllByText(BRAND)).toHaveLength(0);
  },
  15_000,
);
