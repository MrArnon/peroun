import { act, cleanup, render, waitFor } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, expect, test, vi } from "vitest";

type Size = { cols: number; rows: number };
type Listener = (e: Size) => void;

const h = vi.hoisted(() => ({
  size: { cols: 90, rows: 28 },
  terminals: [] as Array<{
    element: HTMLElement | null;
    open: ReturnType<typeof vi.fn>;
    write: ReturnType<typeof vi.fn>;
    dispose: ReturnType<typeof vi.fn>;
    reset: ReturnType<typeof vi.fn>;
    clear: ReturnType<typeof vi.fn>;
  }>,
  fits: [] as Array<{ fit: ReturnType<typeof vi.fn> }>,
  dataListeners: [] as Array<(p: { id: string; dataBase64: string }) => void>,
  unlistens: [] as Array<ReturnType<typeof vi.fn>>,
  ptyResize: vi.fn(),
}));

vi.mock("@xterm/xterm", () => ({
  Terminal: class {
    options: Record<string, unknown> = {};
    element: HTMLElement | null = null;
    cols = 80;
    rows = 24;
    resizeListeners: Listener[] = [];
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
    onResize = (cb: Listener) => {
      this.resizeListeners.push(cb);
      return { dispose: vi.fn() };
    };
    attachCustomKeyEventHandler = vi.fn();
    registerLinkProvider = () => ({ dispose: vi.fn() });
    resize = vi.fn((cols: number, rows: number) => this.setSize({ cols, rows }));
    setSize(next: Size) {
      if (next.cols === this.cols && next.rows === this.rows) return;
      this.cols = next.cols;
      this.rows = next.rows;
      for (const l of this.resizeListeners) l({ ...next });
    }
    constructor() {
      h.terminals.push(this);
    }
  },
}));

vi.mock("@xterm/addon-fit", () => ({
  FitAddon: class {
    term: { setSize(s: Size): void } | null = null;
    activate(t: { setSize(s: Size): void }) {
      this.term = t;
    }
    dispose() {}
    fit = vi.fn(() => this.term?.setSize({ ...h.size }));
    proposeDimensions = () => ({ ...h.size });
    constructor() {
      h.fits.push(this);
    }
  },
}));

vi.mock("../../src/api", () => ({
  ptyWrite: vi.fn().mockResolvedValue(undefined),
  ptyResize: h.ptyResize,
  ptyClose: vi.fn().mockResolvedValue(undefined),
  ptyList: vi.fn().mockResolvedValue([]),
  onPtyData: (cb: (p: { id: string; dataBase64: string }) => void) => {
    h.dataListeners.push(cb);
    const off = vi.fn();
    h.unlistens.push(off);
    return Promise.resolve(off);
  },
  onPtyExit: () => {
    const off = vi.fn();
    h.unlistens.push(off);
    return Promise.resolve(off);
  },
}));

class FakeResizeObserver {
  constructor(private readonly callback: ResizeObserverCallback) {}
  observe(target: Element) {
    queueMicrotask(() =>
      this.callback(
        [{ target, contentRect: { width: 800, height: 600 } } as unknown as ResizeObserverEntry],
        this as unknown as ResizeObserver,
      ),
    );
  }
  unobserve() {}
  disconnect() {}
}

import { TERMINAL_PARK_MS } from "../../src/releaseLimits";
import { releaseTerminal, TerminalTab } from "../../src/TerminalTab";
import { resolvedTheme, terminalTheme } from "../../src/theme";

const used = new Set<string>();
const sizeProps = ["clientWidth", "clientHeight", "offsetWidth", "offsetHeight"] as const;
const savedSizes = new Map<string, PropertyDescriptor | undefined>();

beforeAll(async () => {
  await import("../../src/terminalAttach");
});

beforeEach(() => {
  h.size = { cols: 90, rows: 28 };
  h.terminals.length = 0;
  h.fits.length = 0;
  h.dataListeners.length = 0;
  h.unlistens.length = 0;
  h.ptyResize.mockReset();
  h.ptyResize.mockResolvedValue(undefined);
  vi.stubGlobal("ResizeObserver", FakeResizeObserver);
  for (const p of sizeProps) {
    savedSizes.set(p, Object.getOwnPropertyDescriptor(HTMLElement.prototype, p));
    Object.defineProperty(HTMLElement.prototype, p, {
      configurable: true,
      get: () => (p.endsWith("Width") ? 800 : 600),
    });
  }
});

afterEach(() => {
  cleanup();
  for (const id of used) releaseTerminal(id);
  used.clear();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  for (const p of sizeProps) {
    const saved = savedSizes.get(p);
    if (saved) Object.defineProperty(HTMLElement.prototype, p, saved);
    else delete (HTMLElement.prototype as unknown as Record<string, unknown>)[p];
  }
});

function Panes({ ptyId, side }: { ptyId: string; side: "a" | "b" | "none" }) {
  return (
    <>
      <section aria-label="Pane A">{side === "a" && <TerminalTab ptyId={ptyId} />}</section>
      <section aria-label="Pane B">{side === "b" && <TerminalTab ptyId={ptyId} />}</section>
    </>
  );
}

const pane = (name: string) =>
  document.querySelector(`section[aria-label="${name}"]`) as HTMLElement;

const advance = (ms: number) =>
  act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });

const emit = (id: string, text: string) =>
  act(() => {
    for (const l of h.dataListeners) l({ id, dataBase64: btoa(text) });
  });

const written = (t: { write: ReturnType<typeof vi.fn> }) =>
  t.write.mock.calls.map((c) =>
    typeof c[0] === "string" ? c[0] : new TextDecoder().decode(c[0] as Uint8Array),
  );

async function openedIn(paneName: string) {
  await waitFor(() => {
    expect(h.terminals.length).toBeGreaterThan(0);
    const el = h.terminals[0].element;
    expect(el).not.toBeNull();
    expect(pane(paneName).contains(el)).toBe(true);
  });
}

test("a_moved_terminal_keeps_its_object_and_screen", async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const id = "pty-fake-move";
  used.add(id);
  const view = render(<Panes ptyId={id} side="a" />);
  await openedIn("Pane A");
  await waitFor(() => expect(h.dataListeners.length).toBeGreaterThan(0));
  emit(id, "fake-prompt$ ");
  const term = h.terminals[0];
  expect(written(term)).toEqual(["fake-prompt$ "]);
  term.write.mockClear();
  const listenersBefore = h.dataListeners.length;

  view.rerender(<Panes ptyId={id} side="b" />);
  await openedIn("Pane B");
  await advance(16);

  expect(h.terminals).toHaveLength(1);
  expect(h.terminals[0]).toBe(term);
  expect(term.open).toHaveBeenCalledTimes(1);
  expect(term.dispose).not.toHaveBeenCalled();
  expect(pane("Pane B").contains(term.element)).toBe(true);
  expect(pane("Pane A").contains(term.element)).toBe(false);
  expect(term.write).not.toHaveBeenCalled();
  expect(term.reset).not.toHaveBeenCalled();
  expect(term.clear).not.toHaveBeenCalled();
  expect(h.dataListeners).toHaveLength(listenersBefore);
  for (const off of h.unlistens) expect(off).not.toHaveBeenCalled();

  emit(id, "after the move");
  expect(written(term)).toEqual(["after the move"]);

  await advance(20_000);
  expect(term.dispose).not.toHaveBeenCalled();
  expect(h.terminals).toHaveLength(1);
});

test("a_parked_terminal_is_disposed_after_the_limit", async () => {
  expect(TERMINAL_PARK_MS).toBe(10_000);
  const id = "pty-fake-park";
  used.add(id);
  const view = render(<Panes ptyId={id} side="a" />);
  await openedIn("Pane A");
  await waitFor(() => expect(h.dataListeners.length).toBeGreaterThan(0));
  const term = h.terminals[0];

  vi.useFakeTimers();
  view.rerender(<Panes ptyId={id} side="none" />);
  await advance(0);

  const el = term.element as HTMLElement;
  expect(el.isConnected).toBe(true);
  expect(pane("Pane A").contains(el)).toBe(false);
  expect(pane("Pane B").contains(el)).toBe(false);
  for (let n: HTMLElement | null = el; n; n = n.parentElement) {
    expect(getComputedStyle(n).display).not.toBe("none");
  }
  for (const off of h.unlistens) expect(off).not.toHaveBeenCalled();

  await advance(9_999);
  expect(term.dispose).not.toHaveBeenCalled();
  await advance(1);
  expect(term.dispose).toHaveBeenCalled();
  expect(h.unlistens.some((off) => off.mock.calls.length > 0)).toBe(true);
});

test("closing_a_tab_releases_at_once", async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const parkedId = "pty-fake-close-parked";
  used.add(parkedId);
  const parked = render(<Panes ptyId={parkedId} side="a" />);
  await openedIn("Pane A");
  const first = h.terminals[0];
  parked.rerender(<Panes ptyId={parkedId} side="none" />);
  await advance(0);
  expect(first.dispose).not.toHaveBeenCalled();
  releaseTerminal(parkedId);
  expect(first.dispose).toHaveBeenCalledTimes(1);
  parked.unmount();

  h.terminals.length = 0;
  const liveId = "pty-fake-close-live";
  used.add(liveId);
  const live = render(<Panes ptyId={liveId} side="a" />);
  await openedIn("Pane A");
  const second = h.terminals[0];
  releaseTerminal(liveId);
  expect(second.dispose).toHaveBeenCalledTimes(1);
  live.unmount();
  await advance(0);

  render(<Panes ptyId={liveId} side="b" />);
  await waitFor(() => expect(h.terminals).toHaveLength(2));
  expect(h.terminals[1]).not.toBe(second);
  await waitFor(() => expect(pane("Pane B").contains(h.terminals[1].element)).toBe(true));
});

test("the_host_has_the_terminal_background_from_the_start", async () => {
  const id = "pty-fake-background";
  used.add(id);
  const probe = document.createElement("div");
  const expected = terminalTheme(resolvedTheme()).background;
  probe.style.backgroundColor = expected;
  const normalised = probe.style.backgroundColor;
  const painted = (el: HTMLElement) =>
    el.style.backgroundColor === normalised ||
    el.style.background.includes(normalised) ||
    el.style.background.includes(expected);

  const { container } = render(<TerminalTab ptyId={id} />);
  const hosts = [...container.querySelectorAll<HTMLElement>("*")].filter(painted);
  expect(hosts.length).toBeGreaterThan(0);

  await waitFor(() => expect(h.terminals[0]?.element).toBeTruthy());
  const el = h.terminals[0].element as HTMLElement;
  expect(hosts.some((host) => host.contains(el))).toBe(true);
});

test("a_taken_terminal_fits_and_sends_its_size", async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const id = "pty-fake-size";
  used.add(id);
  const view = render(<Panes ptyId={id} side="a" />);
  await openedIn("Pane A");
  await waitFor(() => expect(h.ptyResize).toHaveBeenCalledWith(id, 90, 28));
  await advance(50);
  const fit = h.fits[0].fit;

  h.ptyResize.mockClear();
  const fitsBefore = fit.mock.calls.length;
  view.rerender(<Panes ptyId={id} side="b" />);
  await openedIn("Pane B");
  await waitFor(() => expect(fit.mock.calls.length).toBeGreaterThan(fitsBefore));
  await advance(50);
  expect(h.ptyResize).not.toHaveBeenCalled();

  h.size = { cols: 120, rows: 40 };
  const fitsMoved = fit.mock.calls.length;
  view.rerender(<Panes ptyId={id} side="a" />);
  await openedIn("Pane A");
  await waitFor(() => expect(fit.mock.calls.length).toBeGreaterThan(fitsMoved));
  await waitFor(() => expect(h.ptyResize).toHaveBeenCalledWith(id, 120, 40));
  await advance(50);
  expect(h.ptyResize).toHaveBeenLastCalledWith(id, 120, 40);
  expect(h.ptyResize.mock.calls.every((c) => c[0] === id && c[1] === 120 && c[2] === 40)).toBe(
    true,
  );
  expect(h.terminals).toHaveLength(1);
  expect(h.fits).toHaveLength(1);
});
