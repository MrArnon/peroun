import { cleanup, render, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

type KeyHandler = (e: KeyboardEvent) => boolean;

const h = vi.hoisted(() => ({ handlers: [] as KeyHandler[] }));

vi.mock("@xterm/xterm", () => ({
  Terminal: class {
    options = {};
    write = vi.fn();
    open = vi.fn();
    loadAddon = vi.fn();
    dispose = vi.fn();
    onData = () => ({ dispose: vi.fn() });
    attachCustomKeyEventHandler = (fn: KeyHandler) => {
      h.handlers.push(fn);
    };
  },
}));

vi.mock("@xterm/addon-fit", () => ({
  FitAddon: class {
    fit = vi.fn();
  },
}));

vi.mock("../../src/api", () => ({
  ptyWrite: () => Promise.resolve(),
  ptyResize: () => Promise.resolve(),
  onPtyData: () => Promise.resolve(() => {}),
  onPtyExit: () => Promise.resolve(() => {}),
}));

import { releaseTerminal, TerminalTab } from "../../src/TerminalTab";

afterEach(() => {
  cleanup();
  releaseTerminal("pty-fake-keys");
  vi.restoreAllMocks();
});

const key = (init: KeyboardEventInit & { key: string; code: string }) =>
  new KeyboardEvent("keydown", init);

const handlerOn = async (platform: string) => {
  h.handlers.length = 0;
  vi.spyOn(navigator, "platform", "get").mockReturnValue(platform);
  render(<TerminalTab ptyId="pty-fake-keys" />);
  await waitFor(() => expect(h.handlers).toHaveLength(1));
  return h.handlers[0];
};

test("session_keys_reach_the_app_from_a_terminal", async () => {
  const handles = await handlerOn("Win32");
  expect(handles(key({ key: "Tab", code: "Tab", ctrlKey: true }))).toBe(false);
  expect(handles(key({ key: "Tab", code: "Tab", ctrlKey: true, shiftKey: true }))).toBe(false);
  expect(handles(key({ key: "T", code: "KeyT", ctrlKey: true, shiftKey: true }))).toBe(false);
  expect(handles(key({ key: "`", code: "Backquote", ctrlKey: true }))).toBe(false);
  // Ctrl+L clears the screen in a shell, so it stays the terminal's.
  expect(handles(key({ key: "l", code: "KeyL", ctrlKey: true }))).toBe(true);
});

test("focus_message_leaves_a_terminal_on_mac", async () => {
  const handles = await handlerOn("MacIntel");
  expect(handles(key({ key: "l", code: "KeyL", metaKey: true }))).toBe(false);
  expect(handles(key({ key: "l", code: "KeyL", ctrlKey: true }))).toBe(true);
});
