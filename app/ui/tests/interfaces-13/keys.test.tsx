import { cleanup, render, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { actionFor } from "../../src/keyboard";

type KeyHandler = (e: KeyboardEvent) => boolean;
type Mods = Partial<Record<"metaKey" | "ctrlKey" | "shiftKey" | "altKey", boolean>>;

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
  releaseTerminal("pty-fake-keys-13");
  vi.restoreAllMocks();
});

const ev = (key: string, code: string, mods: Mods = {}) => ({
  key,
  code,
  metaKey: false,
  ctrlKey: false,
  shiftKey: false,
  altKey: false,
  ...mods,
});

test("the_new_keys_are_in_the_table", () => {
  expect(actionFor(ev("J", "KeyJ", { metaKey: true, shiftKey: true }), "mac")).toBe("nextNeedsYou");
  expect(actionFor(ev("Ô", "KeyJ", { metaKey: true, altKey: true, shiftKey: true }), "mac")).toBe(
    "previousNeedsYou",
  );
  expect(actionFor(ev("J", "KeyJ", { ctrlKey: true, shiftKey: true }), "mac")).toBeNull();

  expect(actionFor(ev("J", "KeyJ", { ctrlKey: true, shiftKey: true }), "other")).toBe(
    "nextNeedsYou",
  );
  expect(
    actionFor(ev("J", "KeyJ", { ctrlKey: true, altKey: true, shiftKey: true }), "other"),
  ).toBeNull();
  expect(actionFor(ev("J", "KeyJ", { metaKey: true, shiftKey: true }), "other")).toBeNull();

  expect(actionFor(ev("Tab", "Tab", { ctrlKey: true }), "mac")).toBe("nextSession");
  expect(actionFor(ev("Tab", "Tab", { ctrlKey: true }), "other")).toBe("nextSession");
  expect(actionFor(ev("j", "KeyJ", { metaKey: true }), "mac")).toBeNull();
  expect(actionFor(ev("j", "KeyJ", { ctrlKey: true }), "other")).toBeNull();
});

const key = (init: KeyboardEventInit & { key: string; code: string }) =>
  new KeyboardEvent("keydown", init);

const handlerOn = async (platform: string) => {
  h.handlers.length = 0;
  vi.spyOn(navigator, "platform", "get").mockReturnValue(platform);
  render(<TerminalTab ptyId="pty-fake-keys-13" />);
  await waitFor(() => expect(h.handlers).toHaveLength(1));
  return h.handlers[0];
};

test("the_new_keys_are_in_the_table: a terminal passes them to the app", async () => {
  let handles = await handlerOn("MacIntel");
  expect(handles(key({ key: "J", code: "KeyJ", metaKey: true, shiftKey: true }))).toBe(false);
  expect(
    handles(key({ key: "Ô", code: "KeyJ", metaKey: true, altKey: true, shiftKey: true })),
  ).toBe(false);
  cleanup();
  releaseTerminal("pty-fake-keys-13");

  handles = await handlerOn("Win32");
  expect(handles(key({ key: "J", code: "KeyJ", ctrlKey: true, shiftKey: true }))).toBe(false);
  expect(handles(key({ key: "j", code: "KeyJ", ctrlKey: true }))).toBe(true);
});
