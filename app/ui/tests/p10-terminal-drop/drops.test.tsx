import { cleanup, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { usePlatform } from "../viewer-routing/helpers";
import { mocks } from "../workspace/helpers";
import {
  dragOver,
  dropAt,
  dropHint,
  FakeResizeObserver,
  openScene,
  PTY,
  pasted,
  type Quoting,
  resetScene,
  settle,
  showChat,
  showTerminal,
  usePositions,
} from "./scene";

vi.mock("@xterm/xterm", async () => (await import("./scene")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("./scene")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/viewer/ViewerSlot", async () =>
  (await import("../viewer-routing/helpers")).viewerSlotMock(),
);
vi.mock("@tauri-apps/api/webview", async () => (await import("./scene")).webviewMock());

await import("../../src/api");
const { quotePath } = await import("../../src/terminalDrop");
const { terminalTargetsNow } = await import("../../src/terminalTargets");
const { TERMINAL_DROP_MAX } = await import("../../src/releaseLimits");
const { releaseTerminal } = await import("../../src/TerminalTab");

vi.setConfig({ testTimeout: 20_000 });

const RATIO = 2;
const QUOTINGS: Quoting[] = ["posix", "fish", "powershell", "cmd", "dquote", "plain"];
const CONTROL = /A dropped name holds a control character; type it yourself/;
const UNKNOWN_SHELL = /This terminal's shell is not one Peroun knows how to quote for/;

let ratio: PropertyDescriptor | undefined;

beforeEach(() => {
  resetScene();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  usePlatform(true);
  usePositions(false, RATIO);
  vi.stubGlobal("ResizeObserver", FakeResizeObserver);
  ratio = Object.getOwnPropertyDescriptor(window, "devicePixelRatio");
  Object.defineProperty(window, "devicePixelRatio", { configurable: true, value: RATIO });
});

afterEach(() => {
  cleanup();
  releaseTerminal(PTY);
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  localStorage.clear();
  if (ratio) Object.defineProperty(window, "devicePixelRatio", ratio);
  else delete (window as { devicePixelRatio?: number }).devicePixelRatio;
});

const many = (n: number) => Array.from({ length: n }, (_, i) => `/fake/drop/note ${i + 1}.txt`);

const posixLine = (paths: string[]) => `${paths.map((p) => `'${p}'`).join(" ")} `;

test("drops_insert_quoted_paths", async () => {
  const pane = await openScene("posix");
  const term = await showTerminal(pane);
  const paths = [
    "/fake/drop/My Files/a b.txt",
    "/fake/drop/it's.md",
    "/fake/notes/2026-01-01T0700..2026-01-02T0700.record.md",
  ];
  dropAt(paths);
  await waitFor(() => expect(term.paste).toHaveBeenCalledTimes(1));
  expect(term.paste).toHaveBeenCalledWith(
    "'/fake/drop/My Files/a b.txt' '/fake/drop/it'\\''s.md' " +
      "/fake/notes/2026-01-01T0700..2026-01-02T0700.record.md ",
  );
  expect(term.focus).toHaveBeenCalled();
  await settle();
  expect(term.paste).toHaveBeenCalledTimes(1);
});

test("drops_insert_quoted_paths_on_windows", async () => {
  usePlatform(false);
  usePositions(true, RATIO);
  const pane = await openScene("powershell");
  const term = await showTerminal(pane);
  dropAt(["C:\\My Files\\it's.txt", "C:\\fake\\b.txt"]);
  await waitFor(() => expect(term.paste).toHaveBeenCalledTimes(1));
  expect(term.paste).toHaveBeenCalledWith("'C:\\My Files\\it''s.txt' 'C:\\fake\\b.txt' ");
  expect(term.focus).toHaveBeenCalled();
});

test("drops_refuse_control_characters", async () => {
  const bad = [
    "/fake/drop/a\u001bb.txt",
    "/fake/drop/a\rb.txt",
    "/fake/drop/a\nb.txt",
    "/fake/drop/a\tb.txt",
    "/fake/drop/a\u000fb.txt",
    "/fake/drop/a\u007fb.txt",
    "/fake/drop/a\u009bb.txt",
    "/fake/drop/a\u202eb.txt",
    "/fake/drop/a\u2066b.txt",
    "/fake/drop/a\u200bb.txt",
  ];
  for (const quoting of QUOTINGS) {
    for (const path of bad) {
      expect(quotePath(path, quoting), `${quoting}: ${JSON.stringify(path)}`).toBeNull();
    }
  }

  const pane = await openScene("posix");
  const term = await showTerminal(pane);
  dropAt(["/fake/drop/evil\u001b[201~name.txt"]);
  expect(await screen.findByText(CONTROL)).toBeInTheDocument();
  await settle();
  expect(term.paste).not.toHaveBeenCalled();
  expect(mocks.viewerOpenDropped).not.toHaveBeenCalled();

  dropAt(["/fake/drop/rtl\u202etxt.exe"]);
  await settle();
  expect(term.paste).not.toHaveBeenCalled();
});

test("plain_shells_take_safe_paths_only", async () => {
  const safe = "/fake/drop/alpha-1_b.c+d=e@f%g,h:i.ts";
  expect(quotePath(safe, "plain")).toBe(safe);
  for (const path of ["/fake/drop/a b.txt", "/fake/drop/it's.md", "/fake/drop/a$b", "a;b"]) {
    expect(quotePath(path, "plain"), path).toBeNull();
  }

  const pane = await openScene("plain");
  const term = await showTerminal(pane);
  dropAt(["/fake/drop/a b.txt"]);
  expect(await screen.findByText(UNKNOWN_SHELL)).toBeInTheDocument();
  await settle();
  expect(term.paste).not.toHaveBeenCalled();
  expect(mocks.viewerOpenDropped).not.toHaveBeenCalled();

  dropAt([safe]);
  await waitFor(() => expect(term.paste).toHaveBeenCalledWith(`${safe} `));
  expect(term.paste).toHaveBeenCalledTimes(1);
});

test("drops_are_capped", async () => {
  expect(TERMINAL_DROP_MAX).toBe(20);
  const pane = await openScene("posix");
  const term = await showTerminal(pane);

  const twenty = many(20);
  dropAt(twenty);
  await waitFor(() => expect(term.paste).toHaveBeenCalledWith(posixLine(twenty)));
  await settle();
  expect(screen.queryByText(/more paths? (was|were) not inserted/)).toBeNull();

  term.paste.mockClear();
  const twentyOne = many(21);
  dropAt(twentyOne);
  await waitFor(() => expect(term.paste).toHaveBeenCalledWith(posixLine(twentyOne.slice(0, 20))));
  expect(await screen.findByText(/\b1 more path\b/)).toBeInTheDocument();
  expect(term.paste).toHaveBeenCalledTimes(1);

  term.paste.mockClear();
  const twentyThree = many(23);
  dropAt(twentyThree);
  await waitFor(() => expect(term.paste).toHaveBeenCalledWith(posixLine(twentyThree.slice(0, 20))));
  expect(await screen.findByText(/3 more paths were not inserted/)).toBeInTheDocument();
  expect(pasted().join("")).not.toContain("note 21.txt");
});

test("a_terminal_drop_opens_nothing", async () => {
  const pane = await openScene("posix");
  const term = await showTerminal(pane);
  const tabsBefore = within(pane).getAllByRole("tab").length;
  const paths = ["/fake/drop/alpha.ts", "/fake/drop/beta.md"];

  dragOver(paths);
  await settle();
  expect(dropHint(pane)).toBeNull();

  dropAt(paths);
  await waitFor(() => expect(term.paste).toHaveBeenCalledTimes(1));
  await settle();
  expect(mocks.viewerOpenDropped).not.toHaveBeenCalled();
  expect(mocks.attachmentAddPaths).not.toHaveBeenCalled();
  expect(mocks.viewerOpen).not.toHaveBeenCalled();
  expect(within(pane).getAllByRole("tab")).toHaveLength(tabsBefore);
  expect(dropHint(pane)).toBeNull();
});

test("hidden_terminals_take_no_drop", async () => {
  const pane = await openScene("posix");
  const term = await showTerminal(pane);
  const el = term.element as HTMLElement;
  const holds = (t: { el: HTMLElement }) => t.el.contains(el) || el.contains(t.el);
  await waitFor(() => expect(terminalTargetsNow().some(holds)).toBe(true));

  await showChat(pane);
  await waitFor(() => expect(terminalTargetsNow().some(holds)).toBe(false));

  const paths = ["/fake/drop/alpha.ts"];
  dropAt(paths);
  await waitFor(() => expect(mocks.viewerOpenDropped).toHaveBeenCalledWith(paths));
  await settle();
  expect(pasted()).toEqual([]);
});

test("tree_drags_insert_the_path", async () => {
  const pane = await openScene("posix");
  const term = await showTerminal(pane);
  const el = term.element as HTMLElement;
  const target = await waitFor(() => {
    const found = terminalTargetsNow().find((t) => t.el.contains(el) || el.contains(t.el));
    expect(found).toBeDefined();
    return found as { el: HTMLElement; onInsert: (text: string) => void };
  });
  expect(pane.contains(target.el)).toBe(true);

  target.onInsert("/fake/tree/My Notes/plan.md");
  await waitFor(() => expect(term.paste).toHaveBeenCalledWith("'/fake/tree/My Notes/plan.md' "));
  expect(term.paste).toHaveBeenCalledTimes(1);

  term.paste.mockClear();
  target.onInsert("/fake/tree/a\u001bb.md");
  await settle();
  expect(term.paste).not.toHaveBeenCalled();

  await showChat(pane);
  await waitFor(() => expect(terminalTargetsNow().some((t) => t.el === target.el)).toBe(false));
  expect(mocks.viewerOpenDropped).not.toHaveBeenCalled();
});
