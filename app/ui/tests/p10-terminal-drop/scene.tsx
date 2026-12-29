import { PhysicalPosition } from "@tauri-apps/api/dpi";
import type { Event } from "@tauri-apps/api/event";
import type { DragDropEvent } from "@tauri-apps/api/webview";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, vi } from "vitest";
import { resetViewerApi } from "../viewer-routing/helpers";
import { live, mocks, resetApi } from "../workspace/helpers";

export type Quoting = "posix" | "fish" | "powershell" | "cmd" | "dquote" | "plain";

type Handler = (e: Event<DragDropEvent>) => void;
type Box = { left: number; top: number; right: number; bottom: number };
type Size = { cols: number; rows: number };

export type FakeTerminal = {
  element: HTMLElement | null;
  paste: ReturnType<typeof vi.fn>;
  focus: ReturnType<typeof vi.fn>;
  write: ReturnType<typeof vi.fn>;
};

type Shared = { handlers: Handler[]; terminals: FakeTerminal[] };
const holder = globalThis as { __perounTerminalDrop?: Shared };
holder.__perounTerminalDrop ??= { handlers: [], terminals: [] };
const shared = holder.__perounTerminalDrop;

export const terminals = shared.terminals;

export const PTY = "pty-fake-drop";
export const CHAT_KEY = "k-fake-left";

export const webviewMock = () => ({
  getCurrentWebview: () => ({
    onDragDropEvent: async (handler: Handler) => {
      shared.handlers.push(handler);
      return () => {
        shared.handlers = shared.handlers.filter((h) => h !== handler);
      };
    },
  }),
});

export const xtermMock = () => ({
  Terminal: class {
    options: Record<string, unknown> = {};
    element: HTMLElement | null = null;
    cols = 80;
    rows = 24;
    modes = { bracketedPasteMode: false };
    write = vi.fn();
    reset = vi.fn();
    clear = vi.fn();
    refresh = vi.fn();
    focus = vi.fn();
    blur = vi.fn();
    paste = vi.fn();
    scrollToBottom = vi.fn();
    dispose = vi.fn();
    open = vi.fn((parent: HTMLElement) => {
      const el = document.createElement("div");
      el.className = "terminal xterm";
      el.dataset.fakeTerminal = "yes";
      parent.appendChild(el);
      this.element = el;
    });
    loadAddon = vi.fn((addon: { activate?: (t: unknown) => void }) => addon.activate?.(this));
    onData = () => ({ dispose: vi.fn() });
    onBinary = () => ({ dispose: vi.fn() });
    onTitleChange = () => ({ dispose: vi.fn() });
    onResize = () => ({ dispose: vi.fn() });
    attachCustomKeyEventHandler = vi.fn();
    registerLinkProvider = () => ({ dispose: vi.fn() });
    resize = vi.fn((cols: number, rows: number) => {
      this.cols = cols;
      this.rows = rows;
    });
    constructor() {
      shared.terminals.push(this);
    }
  },
});

export const fitMock = () => ({
  FitAddon: class {
    activate() {}
    dispose() {}
    fit = vi.fn();
    proposeDimensions = (): Size => ({ cols: 90, rows: 28 });
  },
});

export class FakeResizeObserver {
  constructor(private readonly callback: ResizeObserverCallback) {}
  observe(target: Element) {
    queueMicrotask(() =>
      this.callback(
        [{ target, contentRect: { width: 1000, height: 1000 } } as unknown as ResizeObserverEntry],
        this as unknown as ResizeObserver,
      ),
    );
  }
  unobserve() {}
  disconnect() {}
}

// The pane sits right of the window's middle, so a position converted the wrong way misses it.
const WINDOW: Box = { left: 0, top: 0, right: 2000, bottom: 1000 };
const PANE: Box = { left: 1000, top: 0, right: 2000, bottom: 1000 };
const COMPOSER: Box = { left: 1000, top: 800, right: 2000, bottom: 1000 };
const NOWHERE: Box = { left: 0, top: 0, right: 0, bottom: 0 };

export const BODY = { x: 1500, y: 300 };

const inside = (b: Box, x: number, y: number) =>
  x >= b.left && x < b.right && y >= b.top && y < b.bottom;

const rectOf = (r: Box): DOMRect => {
  const width = r.right - r.left;
  const height = r.bottom - r.top;
  return { ...r, x: r.left, y: r.top, width, height, toJSON: () => ({}) } as DOMRect;
};

let region: HTMLElement | null = null;

export const shown = (el: Element) => {
  for (let n: Element | null = el; n; n = n.parentElement) {
    if (n.hasAttribute("hidden")) return false;
    const style = getComputedStyle(n);
    if (style.display === "none" || style.visibility === "hidden") return false;
  }
  return el.isConnected;
};

const boxOf = (el: Element): Box => {
  if (!region || !shown(el)) return NOWHERE;
  if (region.contains(el)) return el.closest(".composer") ? COMPOSER : PANE;
  if (el.contains(region)) return el === document.documentElement ? WINDOW : PANE;
  return NOWHERE;
};

const elementAt = (x: number, y: number): Element | null => {
  if (!inside(WINDOW, x, y)) return null;
  if (!region || !inside(PANE, x, y)) return document.body;
  const term = [...region.querySelectorAll("[data-fake-terminal]")].find(shown);
  if (term) return term;
  const composer = [...region.querySelectorAll(".composer")].find(shown);
  if (composer && inside(COMPOSER, x, y)) return composer.querySelector("textarea") ?? composer;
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
    const out: Element[] = [];
    for (let el = elementAt(x, y); el; el = el.parentElement) out.push(el);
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

let scale = 1;

// The system hands CSS pixels on macOS and Linux and device pixels on Windows.
export const usePositions = (windows: boolean, ratio: number) => {
  scale = windows ? ratio : 1;
};

export const at = (p: { x: number; y: number }) => new PhysicalPosition(p.x * scale, p.y * scale);

export const emit = (payload: DragDropEvent) =>
  withGeometry(() =>
    act(() => {
      for (const h of [...shared.handlers]) h({ event: "tauri://drag-drop", id: 1, payload });
    }),
  );

export const dragOver = (paths: string[], p = BODY) => {
  emit({ type: "enter", paths, position: at(p) });
  emit({ type: "over", position: at(p) });
};

export const dropAt = (paths: string[], p = BODY) => {
  dragOver(paths, p);
  emit({ type: "drop", paths, position: at(p) });
};

export const settle = () =>
  act(async () => {
    await new Promise((r) => setTimeout(r, 80));
  });

export const resetScene = () => {
  shared.handlers = [];
  shared.terminals.length = 0;
  region = null;
  scale = 1;
  resetApi();
  resetViewerApi();
  mocks.attachmentAddPaths = vi.fn().mockResolvedValue([]);
  mocks.attachmentRemove = vi.fn().mockResolvedValue(undefined);
  mocks.viewerOpenDropped = vi
    .fn()
    .mockResolvedValue({ opened: [], folders: 0, refused: 0, more: 0 });
};

const terminalTab = (pane: HTMLElement) =>
  within(pane).getByRole("tab", { name: /Terminal/ }) as HTMLElement;

const chatTab = (pane: HTMLElement) =>
  within(pane)
    .getAllByRole("tab")
    .find((t) => !/Terminal/.test(t.textContent ?? "")) as HTMLElement;

export const visibleTerminal = (): FakeTerminal | undefined =>
  shared.terminals.find((t) => t.element && region?.contains(t.element) && shown(t.element));

export const openScene = async (quoting: Quoting) => {
  mocks.agentList.mockResolvedValue([live(CHAT_KEY, "/fake/left", "ready")]);
  mocks.ptyList.mockResolvedValue([
    { id: PTY, sessionId: "fake-session-1", exited: null, quoting },
  ]);
  // Without a saved layout the pane keeps its Start tab beside the restored ones.
  const tabs = [`chat:${CHAT_KEY}`, `pty:${PTY}`];
  localStorage.setItem(
    "peroun.workspace.layout",
    JSON.stringify({ panes: [{ tabs, active: tabs[0] }], focus: 0 }),
  );
  const App = (await import("../../src/App")).default;
  render(<App />);
  const pane = await screen.findByRole("region", { name: "Pane 1" });
  await waitFor(() => expect(within(pane).getAllByRole("tab")).toHaveLength(2));
  region = pane;
  return pane;
};

export const showTerminal = async (pane: HTMLElement) => {
  fireEvent.click(terminalTab(pane));
  await waitFor(() => expect(terminalTab(pane)).toHaveAttribute("aria-selected", "true"));
  await waitFor(() => expect(visibleTerminal()).toBeDefined());
  await waitFor(() => expect(shared.handlers.length).toBeGreaterThan(0));
  await settle();
  const term = visibleTerminal() as FakeTerminal;
  term.paste.mockClear();
  term.focus.mockClear();
  return term;
};

export const showChat = async (pane: HTMLElement) => {
  fireEvent.click(chatTab(pane));
  await waitFor(() => expect(chatTab(pane)).toHaveAttribute("aria-selected", "true"));
  await waitFor(() =>
    expect(within(pane).getByRole("textbox", { name: "Message" })).toBeInTheDocument(),
  );
  await waitFor(() => expect(visibleTerminal()).toBeUndefined());
  await settle();
};

export const pasted = () => terminals.flatMap((t) => t.paste.mock.calls.map((c) => c[0]));

export const dropHint = (pane: HTMLElement) => within(pane).queryByText("Drop to open");
