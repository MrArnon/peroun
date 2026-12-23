import { cleanup, render, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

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

import { TerminalTab } from "../../src/TerminalTab";
import { focusInto } from "../../src/workspace/focus";

beforeEach(() => {
  h.handlers.length = 0;
  vi.spyOn(navigator, "platform", "get").mockReturnValue("Win32");
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const key = (init: KeyboardEventInit & { key: string; code: string }, type = "keydown") =>
  new KeyboardEvent(type, init);

test("terminal_lets_pane_shortcuts_reach_the_app", async () => {
  render(<TerminalTab ptyId="pty-1" />);
  await waitFor(() => expect(h.handlers).toHaveLength(1));
  const xtermHandles = h.handlers[0];

  for (const n of ["1", "2", "3", "4"]) {
    expect(xtermHandles(key({ key: n, code: `Digit${n}`, ctrlKey: true })), n).toBe(false);
  }
  expect(xtermHandles(key({ key: "c", code: "KeyC", ctrlKey: true }))).toBe(true);
  expect(xtermHandles(key({ key: "w", code: "KeyW", ctrlKey: true }))).toBe(true);
  expect(xtermHandles(key({ key: "3", code: "Digit3" }))).toBe(true);
  expect(xtermHandles(key({ key: "1", code: "Digit1", ctrlKey: true }, "keyup"))).toBe(true);
});

function PaneFixture() {
  return (
    <section aria-label="Pane 1">
      <div role="tablist" aria-label="Tabs">
        <button type="button" role="tab" id="tab-a" aria-selected="true">
          zsh
        </button>
      </div>
      <div role="tabpanel" className="panel" aria-labelledby="tab-a">
        <textarea aria-label="Terminal input" />
      </div>
    </section>
  );
}

test("pane_shortcut_toggles_between_content_and_tab_strip", () => {
  const { getByRole, getByLabelText } = render(<PaneFixture />);
  const input = getByLabelText("Terminal input");
  const tab = getByRole("tab", { name: "zsh" });

  focusInto("Pane 1");
  expect(input).toHaveFocus();

  focusInto("Pane 1");
  expect(tab).toHaveFocus();

  focusInto("Pane 1");
  expect(input).toHaveFocus();
});
