import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import type { PdfDoc } from "../../src/viewer/pdf/library";
import * as library from "../../src/viewer/pdf/library";
import {
  OUTLINE_MAX_DEPTH,
  OUTLINE_MAX_ITEMS,
  OUTLINE_TITLE_MAX,
} from "../../src/viewer/pdf/limits";
import PdfView from "../../src/viewer/pdf/PdfView";
import * as viewerApi from "../../src/viewer/viewerApi";
import {
  fakeBytes,
  scrollIntoView,
  stubLayout,
  stubObservers,
  viewProps,
  watchedBoxes,
} from "../media-viewer/helpers";
import {
  allItems,
  clickItem,
  current,
  type Dest,
  expectPage,
  focusTree,
  item,
  maxScrollTop,
  node,
  type OutlineDoc,
  type OutlineNode,
  openOutline,
  outlineButton,
  outlineDoc,
  outlineFile,
  ownText,
  press,
  ref,
} from "./helpers";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/viewer/pdf/library", () => {
  class PdfPasswordError extends Error {}
  return { openPdf: vi.fn(), PdfPasswordError, PDF_OPTIONS: {} };
});

let restoreLayout: () => void;

beforeEach(() => {
  vi.spyOn(navigator, "platform", "get").mockReturnValue("MacIntel");
  vi.mocked(viewerApi.viewerBytes).mockReset().mockResolvedValue(fakeBytes());
  vi.mocked(api.viewerOpenDefault).mockReset().mockResolvedValue(undefined);
  vi.mocked(library.openPdf).mockReset();
  restoreLayout = stubLayout();
  stubObservers();
});

afterEach(() => {
  cleanup();
  restoreLayout();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

async function show(doc: OutlineDoc) {
  vi.mocked(library.openPdf).mockResolvedValueOnce(doc as unknown as PdfDoc);
  const view = render(<PdfView {...viewProps(outlineFile)} />);
  await waitFor(() => expect(watchedBoxes()).toHaveLength(Math.min(doc.pages, 3)));
  await waitFor(() => expect(doc.getOutline).toHaveBeenCalled());
  await act(async () => {});
  return view;
}

const MARKUP = '<img src="fake-src" onerror="fakeHandler()"> Fake markup title';

const named: Record<string, Dest> = {
  "chapter-gamma": [ref(3), { name: "Fit" }],
  "delta-detail": [ref(4), { name: "XYZ" }, 72, 200, 0],
};

const sample = (): OutlineNode[] => [
  node("Alpha chapter", [ref(1), { name: "Fit" }]),
  node("Gamma chapter", "chapter-gamma"),
  node(
    "Delta chapter",
    [ref(4), { name: "XYZ" }, 0, 800, null],
    [node("Delta detail", "delta-detail")],
  ),
  node(MARKUP, [ref(2), { name: "Fit" }]),
];

test("outline_panel_lists_items", async () => {
  for (const none of [null, []]) {
    const view = await show(outlineDoc(5, none));
    expect(outlineButton()).toBeNull();
    expect(screen.queryByRole("tree")).toBeNull();
    view.unmount();
  }

  await show(outlineDoc(5, sample(), named));
  const toggle = outlineButton() as HTMLElement;
  expect(toggle).not.toBeNull();
  expect(toggle).toHaveAttribute("aria-expanded");
  const tree = await openOutline();
  expect(tree).toBeInTheDocument();

  const top = ["Alpha chapter", "Gamma chapter", "Delta chapter", MARKUP];
  for (const title of top) {
    const el = item(title);
    expect(el, title).toBeDefined();
    expect(el).toHaveAttribute("aria-level", "1");
  }
  expect(tree.querySelector("img")).toBeNull();
  const delta = item("Delta chapter") as Element;
  expect(delta).toHaveAttribute("aria-expanded", "false");
  expect(item("Delta detail")).toBeUndefined();

  focusTree();
  expect(current()).toBe(item("Alpha chapter"));
  await press("ArrowDown");
  expect(current()).toBe(item("Gamma chapter"));
  await press("ArrowDown");
  expect(current()).toBe(item("Delta chapter"));
  await press("ArrowRight");
  expect(item("Delta chapter")).toHaveAttribute("aria-expanded", "true");
  expect(item("Delta detail")).toHaveAttribute("aria-level", "2");
  await press("ArrowRight");
  expect(current()).toBe(item("Delta detail"));
  await press("ArrowLeft");
  expect(current()).toBe(item("Delta chapter"));
  await press("ArrowLeft");
  expect(item("Delta chapter")).toHaveAttribute("aria-expanded", "false");
  expect(item("Delta detail")).toBeUndefined();
  await press("ArrowUp");
  expect(current()).toBe(item("Gamma chapter"));

  await act(async () => toggle.click());
  expect(toggle).toHaveAttribute("aria-expanded", "false");
  await waitFor(() => expect(screen.queryByRole("tree")).toBeNull());
});

test("outline_moves_to_pages", async () => {
  const doc = outlineDoc(5, sample(), named);
  await show(doc);
  await expectPage(1, 5);
  await openOutline();

  clickItem(item("Gamma chapter") as Element);
  await waitFor(() => expect(doc.getDestination).toHaveBeenCalledWith("chapter-gamma"));
  await waitFor(() => expect(doc.getPageIndex).toHaveBeenCalledWith(ref(3)));
  await expectPage(3, 5);

  focusTree();
  while (current() !== item("Delta chapter")) {
    const before = current();
    await press("ArrowDown");
    expect(current()).not.toBe(before);
  }
  await press("Enter");
  await waitFor(() => expect(doc.getPageIndex).toHaveBeenCalledWith(ref(4)));
  await expectPage(4, 5);
  const atTop = maxScrollTop();
  scrollIntoView.mockClear();

  if (!item("Delta detail")) await press("ArrowRight");
  await press("ArrowRight");
  expect(current()).toBe(item("Delta detail"));
  doc.getPageIndex.mockClear();
  await press("Enter");
  await waitFor(() => expect(doc.getDestination).toHaveBeenCalledWith("delta-detail"));
  await waitFor(() => expect(doc.getPageIndex).toHaveBeenCalledWith(ref(4)));
  await expectPage(4, 5);
  const box4 = document.querySelector('.pdf-page[data-page="4"]');
  await waitFor(() => {
    const inside = scrollIntoView.mock.contexts.some(
      (el) => box4 !== null && el !== box4 && box4.contains(el as Element),
    );
    expect(inside || maxScrollTop() > atTop).toBe(true);
  });
});

const cut = () => screen.queryByText(/Outline cut/);

function chain(depth: number): OutlineNode[] {
  let items: OutlineNode[] = [];
  for (let level = depth; level >= 1; level--)
    items = [node(`Level ${level} fake`, [ref(1), { name: "Fit" }], items)];
  return items;
}

async function walkDown(levels: number) {
  focusTree();
  for (let level = 1; level < levels; level++) {
    if (!item(`Level ${level + 1} fake`)) await press("ArrowRight");
    await press("ArrowRight");
  }
}

test("outline_bounds_hold", { timeout: 180_000 }, async () => {
  const flatOf = (n: number) =>
    Array.from({ length: n }, (_, i) => node(`Fake item ${i + 1}`, [ref(1), { name: "Fit" }]));

  let view = await show(outlineDoc(2, flatOf(OUTLINE_MAX_ITEMS)));
  await openOutline();
  expect(allItems()).toHaveLength(OUTLINE_MAX_ITEMS);
  expect(cut()).toBeNull();
  view.unmount();

  view = await show(outlineDoc(2, flatOf(OUTLINE_MAX_ITEMS + 1)));
  await openOutline();
  expect(allItems()).toHaveLength(OUTLINE_MAX_ITEMS);
  expect(allItems().some((el) => ownText(el) === `Fake item ${OUTLINE_MAX_ITEMS + 1}`)).toBe(false);
  expect(cut()).not.toBeNull();
  view.unmount();

  view = await show(outlineDoc(2, chain(OUTLINE_MAX_DEPTH)));
  await openOutline();
  await walkDown(OUTLINE_MAX_DEPTH);
  expect(current()).toBe(item(`Level ${OUTLINE_MAX_DEPTH} fake`));
  expect(current()).toHaveAttribute("aria-level", String(OUTLINE_MAX_DEPTH));
  expect(cut()).toBeNull();
  view.unmount();

  view = await show(outlineDoc(2, chain(OUTLINE_MAX_DEPTH + 1)));
  await openOutline();
  await walkDown(OUTLINE_MAX_DEPTH);
  expect(current()).toBe(item(`Level ${OUTLINE_MAX_DEPTH} fake`));
  await press("ArrowRight");
  await press("ArrowRight");
  expect(screen.queryByText(`Level ${OUTLINE_MAX_DEPTH + 1} fake`)).toBeNull();
  const levels = allItems().map((el) => Number(el.getAttribute("aria-level")));
  expect(Math.max(...levels)).toBe(OUTLINE_MAX_DEPTH);
  expect(cut()).not.toBeNull();
  view.unmount();

  const exact = `T${"a".repeat(OUTLINE_TITLE_MAX - 1)}`;
  const over = `U${"b".repeat(OUTLINE_TITLE_MAX)}`;
  await show(
    outlineDoc(2, [node(exact, [ref(1), { name: "Fit" }]), node(over, [ref(2), { name: "Fit" }])]),
  );
  await openOutline();
  expect(item(exact)).toBeDefined();
  const shown = allItems()
    .map(ownText)
    .find((t) => t.startsWith("Ub")) as string;
  expect(shown).toBeDefined();
  expect(shown).not.toBe(over);
  expect(shown.length).toBeLessThanOrEqual(OUTLINE_TITLE_MAX);
  expect(shown.length).toBeGreaterThanOrEqual(OUTLINE_TITLE_MAX - 1);
  expect(over.startsWith(shown.replace(/…$/, ""))).toBe(true);
});

const LINK = "https://example.invalid/fake-outline-link";
const UNSAFE = "fake-scheme://example.invalid/fake-unsafe-link";

function callCounts(doc: OutlineDoc): string[] {
  const modules = { api, viewerApi, library } as Record<string, Record<string, unknown>>;
  const counts = Object.entries(modules).flatMap(([name, mod]) =>
    Object.entries(mod)
      .filter(([, value]) => vi.isMockFunction(value))
      .map(([key, value]) => `${name}.${key}:${vi.mocked(value as () => void).mock.calls.length}`),
  );
  counts.push(`getDestination:${doc.getDestination.mock.calls.length}`);
  counts.push(`getPageIndex:${doc.getPageIndex.mock.calls.length}`);
  return counts;
}

const tooltipOf = (el: Element) =>
  [el, ...el.querySelectorAll("[title]")].map((e) => e.getAttribute("title") ?? "").join(" ");

test("external_outline_items_are_inert", async () => {
  const open = vi.spyOn(window, "open").mockImplementation(() => null);
  const doc = outlineDoc(
    5,
    [
      node("Gamma chapter", "chapter-gamma"),
      node("Fake link", null, [], { url: LINK, unsafeUrl: LINK }),
      node("Fake unsafe link", null, [], { unsafeUrl: UNSAFE }),
    ],
    named,
  );
  await show(doc);
  await expectPage(1, 5);
  const tree = await openOutline();
  await act(async () => {});

  for (const [title, address] of [
    ["Fake link", LINK],
    ["Fake unsafe link", UNSAFE],
  ]) {
    const el = item(title) as Element;
    expect(el, title).toBeDefined();
    expect(tooltipOf(el)).toContain(address);
    const before = callCounts(doc);
    clickItem(el);
    await act(async () => {});
    focusTree();
    while (current() !== item(title)) {
      const was = current();
      await press("ArrowDown");
      expect(current()).not.toBe(was);
    }
    await press("Enter");
    await act(async () => {});
    expect(callCounts(doc)).toEqual(before);
    await expectPage(1, 5);
  }
  expect(doc.getDestination).not.toHaveBeenCalled();
  expect(doc.getPageIndex).not.toHaveBeenCalled();
  expect(open).not.toHaveBeenCalled();
  expect(tree.querySelector("a[href]")).toBeNull();
  expect(tree.innerHTML).not.toMatch(/href=/i);
});
