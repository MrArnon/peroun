import { PhysicalPosition } from "@tauri-apps/api/dpi";
import type { Event } from "@tauri-apps/api/event";
import type { DragDropEvent } from "@tauri-apps/api/webview";
import { act, waitFor, within } from "@testing-library/react";
import { expect, vi } from "vitest";
import type { ViewerFile } from "../../src/api";
import { fakeFile, seed } from "../viewer-routing/helpers";
import { mocks } from "../workspace/helpers";

type Handler = (e: Event<DragDropEvent>) => void;
type Box = { left: number; top: number; right: number; bottom: number };

const holder = globalThis as { __perounPaneDrop?: { handlers: Handler[] } };
holder.__perounPaneDrop ??= { handlers: [] };
export const dnd = holder.__perounPaneDrop;

export const webviewMock = () => ({
  getCurrentWebview: () => ({
    onDragDropEvent: async (handler: Handler) => {
      dnd.handlers.push(handler);
      return () => {
        dnd.handlers = dnd.handlers.filter((h) => h !== handler);
      };
    },
  }),
});

// At one device pixel per CSS pixel every system hands the same drop position.
export const RATIO = 1;
export const PATHS = ["/fake/drop/alpha.ts", "/fake/drop/beta.md"];

const PANE_BOXES: Box[] = [
  { left: 0, top: 0, right: 1000, bottom: 1000 },
  { left: 1000, top: 0, right: 2000, bottom: 1000 },
];
const COMPOSER_BOXES: Box[] = [
  { left: 0, top: 800, right: 1000, bottom: 1000 },
  { left: 1000, top: 800, right: 2000, bottom: 1000 },
];
const WINDOW: Box = { left: 0, top: 0, right: 2000, bottom: 1000 };
const NOWHERE: Box = { left: 0, top: 0, right: 0, bottom: 0 };

export const RIGHT_BODY = { x: 1500, y: 300 };
export const RIGHT_COMPOSER = { x: 1500, y: 900 };

const rectOf = (r: Box): DOMRect => {
  const width = r.right - r.left;
  const height = r.bottom - r.top;
  return { ...r, x: r.left, y: r.top, width, height, toJSON: () => ({}) } as DOMRect;
};

const inside = (b: Box, x: number, y: number) =>
  x >= b.left && x < b.right && y >= b.top && y < b.bottom;

let regions: HTMLElement[] = [];

const boxOf = (el: Element): Box => {
  const pane = regions.findIndex((r) => r.contains(el));
  if (pane >= 0) return el.closest(".composer") ? COMPOSER_BOXES[pane] : PANE_BOXES[pane];
  const held = regions.filter((r) => el.contains(r));
  if (held.length === 1) return PANE_BOXES[regions.indexOf(held[0])];
  return held.length > 1 ? WINDOW : NOWHERE;
};

const elementAt = (x: number, y: number): Element | null => {
  const pane = PANE_BOXES.findIndex((b) => inside(b, x, y));
  if (pane < 0) return null;
  const region = regions[pane];
  if (inside(COMPOSER_BOXES[pane], x, y)) {
    const box = region.querySelector(".composer");
    return box?.querySelector("textarea") ?? box ?? region;
  }
  return region;
};

const withGeometry = (run: () => void) => {
  const rects = vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (
    this: Element,
  ) {
    return rectOf(boxOf(this));
  });
  const doc = document as unknown as Record<string, unknown>;
  const saved = { one: doc.elementFromPoint, all: doc.elementsFromPoint };
  doc.elementFromPoint = (x: number, y: number) => elementAt(x, y);
  doc.elementsFromPoint = (x: number, y: number) => {
    const hit = elementAt(x, y);
    const out: Element[] = [];
    for (let el = hit; el; el = el.parentElement) out.push(el);
    return out;
  };
  try {
    run();
  } finally {
    rects.mockRestore();
    doc.elementFromPoint = saved.one;
    doc.elementsFromPoint = saved.all;
  }
};

export const at = (p: { x: number; y: number }) => new PhysicalPosition(p.x * RATIO, p.y * RATIO);

export const emit = (payload: DragDropEvent) =>
  withGeometry(() =>
    act(() => {
      for (const h of [...dnd.handlers]) h({ event: "tauri://drag-drop", id: 1, payload });
    }),
  );

export const dragOver = (p: { x: number; y: number }, paths = PATHS) => {
  emit({ type: "enter", paths, position: at(p) });
  emit({ type: "over", position: at(p) });
};

export const dropAt = (p: { x: number; y: number }, paths = PATHS) => {
  dragOver(p, paths);
  emit({ type: "drop", paths, position: at(p) });
};

export const dropped = (opened: ViewerFile[], over: { folders?: number; more?: number } = {}) => ({
  opened,
  folders: over.folders ?? 0,
  refused: 0,
  more: over.more ?? 0,
});

export const files = (paths: string[]) =>
  paths.map((path, i) => fakeFile(path, { id: `fake-drop-${i}` }));

export const resetDrop = () => {
  dnd.handlers = [];
  regions = [];
  mocks.attachmentAddPaths = vi.fn().mockResolvedValue([]);
  mocks.attachmentRemove = vi.fn().mockResolvedValue(undefined);
  mocks.viewerOpenDropped = vi.fn().mockResolvedValue(dropped([]));
};

export const twoPanes = async () => {
  const found = await seed(
    [
      { tabs: ["chat:k1"], active: "chat:k1" },
      { tabs: ["chat:k2"], active: "chat:k2" },
    ],
    0,
    [
      ["k1", "/fake/left"],
      ["k2", "/fake/right"],
    ],
  );
  for (const region of found) {
    await waitFor(() =>
      expect(within(region).getByRole("textbox", { name: "Message" })).toBeInTheDocument(),
    );
  }
  regions = found;
  await waitFor(() => expect(dnd.handlers.length).toBeGreaterThanOrEqual(4));
  return found;
};

export const dropHint = (pane: HTMLElement) => within(pane).queryByText("Drop to open");
