import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

const h = vi.hoisted(() => ({
  terminals: [] as Array<{
    write: ReturnType<typeof vi.fn>;
    dataCb: ((d: string) => void) | null;
  }>,
  dataListeners: [] as Array<(p: { id: string; dataBase64: string }) => void>,
  ptyWrite: vi.fn(),
}));

vi.mock("@xterm/xterm", () => ({
  Terminal: class {
    write = vi.fn();
    dataCb: ((d: string) => void) | null = null;
    open = vi.fn();
    loadAddon = vi.fn();
    dispose = vi.fn();
    onData = (cb: (d: string) => void) => {
      this.dataCb = cb;
      return { dispose: vi.fn() };
    };
    constructor() {
      h.terminals.push(this);
    }
  },
}));

vi.mock("@xterm/addon-fit", () => ({
  FitAddon: class {
    fit = vi.fn();
  },
}));

vi.mock("../src/api", () => ({
  ptyWrite: h.ptyWrite,
  onPtyData: (cb: (p: { id: string; dataBase64: string }) => void) => {
    h.dataListeners.push(cb);
    return Promise.resolve(() => {});
  },
  onPtyExit: () => Promise.resolve(() => {}),
  getTranscript: () => Promise.resolve([]),
}));

import { releaseTerminal, TerminalTab } from "../src/TerminalTab";
import { TranscriptView } from "../src/TranscriptView";

beforeEach(() => {
  releaseTerminal("pty-1");
  h.terminals.length = 0;
  h.dataListeners.length = 0;
  h.ptyWrite.mockReset();
  h.ptyWrite.mockResolvedValue(undefined);
});

test("writes_keystrokes_via_api", async () => {
  render(<TerminalTab ptyId="pty-1" />);
  await waitFor(() => expect(h.terminals[0]?.dataCb).not.toBeNull());
  h.terminals[0].dataCb!("ls\r");
  expect(h.ptyWrite).toHaveBeenCalledWith("pty-1", btoa("ls\r"));
});

test("renders_incoming_data", async () => {
  render(<TerminalTab ptyId="pty-1" />);
  await waitFor(() => expect(h.dataListeners.length).toBeGreaterThan(0));
  act(() => {
    for (const l of h.dataListeners) {
      l({ id: "pty-1", dataBase64: btoa("hello") });
      l({ id: "pty-2", dataBase64: btoa("other") });
    }
  });
  const writes = h.terminals[0].write.mock.calls;
  expect(writes).toHaveLength(1);
  expect(writes[0][0]).toBeInstanceOf(Uint8Array);
  expect(new TextDecoder().decode(writes[0][0])).toBe("hello");
});

test("open_in_terminal_disabled_for_subagent", async () => {
  const onOpenTerminal = vi.fn();
  render(<TranscriptView sessionId="child" parentId="parent" onOpenTerminal={onOpenTerminal} />);
  const button = await screen.findByRole("button", { name: "Open in terminal" });
  expect(button).toBeDisabled();
  expect(button).toHaveAttribute("title", "Resume the parent session");
  fireEvent.click(button);
  expect(onOpenTerminal).not.toHaveBeenCalled();
});
