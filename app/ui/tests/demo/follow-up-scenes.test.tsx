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
import { DEMO_STATES, FOLLOW_UP_STATES, type FollowUpState, sceneFor } from "../../src/demo/scenes";
import { STEPS } from "../../src/demo/steps";
import { saveLayout } from "../../src/workspace/store";
import { type BlobUrls, stubBlobUrls, stubObservers } from "../media-viewer/helpers";
import { installMatchMedia, tauri } from "../theme/harness";

// The viewers' lists show their first rows, as jsdom lays out nothing.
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
    text: async () => `Page ${n} of a fake handbook.`,
    textLayer: async (box: HTMLElement) => {
      box.textContent = `Page ${n} of a fake handbook.`;
    },
  });
  const item = (title: string, page: number, items: unknown[] = []) => ({
    title,
    bold: false,
    italic: false,
    color: new Uint8ClampedArray([0, 0, 0]),
    dest: [{ num: 100 + page, gen: 0 }, { name: "XYZ" }, 0, 700, null],
    url: null,
    unsafeUrl: undefined,
    newWindow: undefined,
    count: undefined,
    items,
  });
  const openPdf = async () => ({
    pages: 3,
    page: async (n: number) => page(n),
    destroy: () => {},
    getOutline: async () => [
      item("Fake chapter one", 1, [item("Fake section", 2)]),
      item("Fake chapter two", 3),
    ],
    getDestination: async () => null,
    getPageIndex: async (r: { num: number }) => r.num - 101,
  });
  return { openPdf, PdfPasswordError, PDF_OPTIONS: {} };
});

type Key = { role: string; options: ByRoleOptions; text?: string | RegExp };

const KEY: Record<FollowUpState, Key> = {
  "review-comments": {
    role: "menu",
    options: { name: "Send to session" },
    text: "2 comments",
  },
  "review-diff": {
    role: "radio",
    options: { name: "Side by side", checked: true },
    text: "Change rejected",
  },
  "table-filters": {
    role: "textbox",
    options: { name: "Filter depot" },
    text: /^1,234 of 12,345 rows · CSV/,
  },
  "table-sql": {
    role: "textbox",
    options: { name: "SQL query" },
    text: "10,000 rows (cut at 10,000)",
  },
  "table-isolated": {
    role: "grid",
    options: { name: "readings.parquet" },
    text: /Parquet · Read in a separate process/,
  },
  "html-files": {
    role: "button",
    options: { name: "Without its files" },
    text: "3 files not loaded (not found)",
  },
  "slides-layout": {
    role: "button",
    options: { name: "Slides", pressed: true },
    text: "Chart not shown",
  },
  "notebook-widgets": {
    role: "group",
    options: { name: "Steps" },
    text: "ValueError: steps must be at most 30",
  },
  "pdf-outline": {
    role: "button",
    options: { name: "Outline", expanded: true },
    text: "Fake chapter one",
  },
  "system-preview": {
    role: "img",
    options: { name: "Preview of demo-clip.mkv" },
    text: "A still preview drawn by the system",
  },
  "pane-drop": { role: "textbox", options: { name: "Message" }, text: "Drop to open" },
};

const BRAND = /claude|anthropic|openai|codex|gemini|copilot|cursor/i;

const STATES: Partial<Record<FollowUpState, () => void>> = {
  "review-comments": () => {
    expect(screen.getAllByRole("listitem", { name: /^Comment on line/ })).toHaveLength(2);
    expect(document.querySelectorAll(".code-check")).toHaveLength(1);
    expect(screen.getByRole("menuitem").textContent).toContain("beta");
  },
  "review-diff": () => {
    expect(screen.getByRole("listitem", { name: "Comment on lines 18 to 21" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Undo" })).toBeInTheDocument();
  },
  "table-sql": () => {
    expect(screen.getByRole("button", { name: "Back to the file" })).toBeInTheDocument();
  },
  "html-files": () => {
    expect(document.body.textContent).toContain("3 files loaded");
  },
  "slides-layout": () => {
    expect(document.querySelector(".slide-picture img")).not.toBeNull();
    expect(document.body.textContent).toContain("Demo quarter in review");
  },
  "notebook-widgets": () => {
    expect(screen.getByRole("group", { name: "Mode" })).toBeInTheDocument();
    expect(document.querySelector(".nb-error .ansi-fg-1")).not.toBeNull();
  },
  "pdf-outline": () => {
    expect(screen.getAllByRole("treeitem").length).toBeGreaterThan(1);
  },
  "pane-drop": () => {
    expect(document.querySelectorAll(".pane-drop[data-over]").length).toBeGreaterThan(0);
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
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  delete (navigator as { platform?: string }).platform;
});

test("every follow-up scene is listed in the demo index", () => {
  const ids = DEMO_STATES.map((s) => s.id);
  for (const state of FOLLOW_UP_STATES) expect(ids).toContain(state);
});

test.each([...FOLLOW_UP_STATES])(
  "scene %s shows its key element",
  async (state) => {
    // Every element is a 1000 by 800 box, the message boxes none, so a drag lands in a pane's body.
    if (state === "pane-drop")
      vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (
        this: Element,
      ) {
        const size = this.closest(".composer-box") ? 0 : 1;
        return new DOMRect(0, 0, 1000 * size, 800 * size);
      });
    const scene = sceneFor(state, Date.now());
    saveLayout(scene.layout);
    installFake(scene);
    render(<App />);

    await STEPS[state]?.();

    const { role, options, text } = KEY[state];
    expect((await screen.findAllByRole(role, options, { timeout: 3000 })).length).toBeGreaterThan(
      0,
    );
    if (text) expect((await screen.findAllByText(text)).length).toBeGreaterThan(0);
    await waitFor(() => STATES[state]?.());
    expect(within(document.body).queryAllByText(BRAND)).toHaveLength(0);
  },
  15_000,
);
