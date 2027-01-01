import { cleanup, render, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

type KeyHandler = (e: KeyboardEvent) => boolean;

const h = vi.hoisted(() => ({
  handlers: [] as KeyHandler[],
  ptyWrite: vi.fn(() => Promise.resolve()),
}));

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
  ptyWrite: h.ptyWrite,
  ptyResize: () => Promise.resolve(),
  onPtyData: () => Promise.resolve(() => {}),
  onPtyExit: () => Promise.resolve(() => {}),
}));

import { actionFor } from "../../src/keyboard";
import { releaseTerminal, TerminalTab } from "../../src/TerminalTab";

afterEach(() => {
  cleanup();
  releaseTerminal("pty-fake-next");
  h.ptyWrite.mockClear();
  vi.restoreAllMocks();
});

const handlerOn = async (platform: string) => {
  h.handlers.length = 0;
  vi.spyOn(navigator, "platform", "get").mockReturnValue(platform);
  render(<TerminalTab ptyId="pty-fake-next" />);
  await waitFor(() => expect(h.handlers).toHaveLength(1));
  return h.handlers[0];
};

const press = (init: KeyboardEventInit) =>
  new KeyboardEvent("keydown", { key: "J", code: "KeyJ", shiftKey: true, ...init });

test("a_focused_terminal_passes_the_key", async () => {
  const mac = press({ metaKey: true });
  expect(actionFor(mac, "mac")).toBe("nextNeedsYou");
  const handlesMac = await handlerOn("MacIntel");
  expect(handlesMac(mac), "⌘⇧J reaches the app").toBe(false);
  expect(handlesMac(press({ metaKey: true, altKey: true })), "⌘⌥⇧J reaches the app").toBe(false);
  cleanup();
  releaseTerminal("pty-fake-next");

  const other = press({ ctrlKey: true });
  expect(actionFor(other, "other")).toBe("nextNeedsYou");
  const handlesOther = await handlerOn("Win32");
  expect(handlesOther(other), "Ctrl+Shift+J reaches the app").toBe(false);
  expect(h.ptyWrite).not.toHaveBeenCalled();
});
