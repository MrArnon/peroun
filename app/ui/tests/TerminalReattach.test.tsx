import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

const h = vi.hoisted(() => ({
  ptyList: vi.fn(),
}));

vi.mock("@xterm/xterm", () => ({
  Terminal: class {
    write = vi.fn();
    open = vi.fn();
    loadAddon = vi.fn();
    dispose = vi.fn();
    onData = () => ({ dispose: vi.fn() });
    onResize = () => ({ dispose: vi.fn() });
    cols = 80;
    rows = 24;
  },
}));

vi.mock("@xterm/addon-fit", () => ({
  FitAddon: class {
    fit = vi.fn();
  },
}));

vi.mock("../src/api", () => ({
  ptyList: h.ptyList,
  ptyWrite: vi.fn().mockResolvedValue(undefined),
  ptyResize: vi.fn().mockResolvedValue(undefined),
  ptyClose: vi.fn().mockResolvedValue(undefined),
  onPtyData: () => Promise.resolve(() => {}),
  onPtyExit: () => Promise.resolve(() => {}),
  listSessions: vi.fn().mockResolvedValue([]),
  searchSessions: vi.fn().mockResolvedValue([]),
  sessionChildren: vi.fn().mockResolvedValue([]),
  getTranscript: vi.fn().mockResolvedValue([]),
  indexStatus: vi.fn().mockResolvedValue({ state: "idle", indexed: 0, total: 0 }),
  onIndexUpdated: () => () => {},
}));

import App from "../src/App";

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

test("reattaches_listed_terminals", async () => {
  h.ptyList.mockResolvedValue([
    { id: "pty-1", sessionId: "s-1", exited: null },
    { id: "pty-2", sessionId: "s-2", exited: null },
  ]);
  render(<App />);
  await waitFor(() => expect(screen.getAllByText("Terminal")).toHaveLength(2));
  expect(h.ptyList).toHaveBeenCalled();
});
