import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import {
  type ClosedTab,
  closedCount,
  MAX_CLOSED,
  popClosed,
  pushClosed,
} from "../../src/workspace/closedTabs";
import { installMatchMedia, tauri } from "../theme/harness";
import { type LiveSession, listeners, live, mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const LAYOUT_KEY = "peroun.workspace.layout";

const alphaSession = (): LiveSession => ({
  ...live("k1", "/repo/alpha", "ready"),
  agentSessionId: "id-1",
});

const row = (id: string, title: string) => ({
  id,
  parentId: null,
  title,
  cwd: "/repo/alpha",
  gitBranch: null,
  updatedMs: 100,
  userMessages: 1,
  childCount: 0,
});

const reopen = () =>
  act(() => {
    fireEvent.keyDown(document.body, {
      key: "T",
      code: "KeyT",
      ctrlKey: true,
      shiftKey: true,
    });
  });

const settle = () =>
  act(async () => {
    await new Promise((r) => setTimeout(r, 50));
  });

const closeChat = async (name: string) => {
  fireEvent.click(screen.getByRole("button", { name: `Close ${name}` }));
  const confirm = await screen.findByRole("alertdialog", { name: "Close session?" });
  fireEvent.click(within(confirm).getByRole("button", { name: "Close session" }));
};

const closeWithoutSession = async (name: string) => {
  fireEvent.click(screen.getByRole("button", { name: `Close ${name}` }));
  await settle();
  const confirm = screen.queryByRole("alertdialog");
  if (confirm) {
    const buttons = within(confirm).getAllByRole("button");
    const go = buttons.filter((b) => b.textContent?.trim() !== "Cancel");
    fireEvent.click(go[go.length - 1]);
  }
};

beforeEach(() => {
  localStorage.clear();
  resetApi();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
  mocks.ptyOpenShell = vi.fn().mockResolvedValue("pty-fake-9");
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  vi.spyOn(navigator, "platform", "get").mockReturnValue("Win32");
  while (closedCount() > 0) popClosed();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("closed_chat_resumes", async () => {
  localStorage.setItem(
    LAYOUT_KEY,
    JSON.stringify({ panes: [{ tabs: ["chat:k1"], active: "chat:k1" }], focus: 0 }),
  );
  mocks.agentList.mockResolvedValue([alphaSession()]);
  render(<App />);
  await screen.findByRole("tab", { name: /alpha/ });

  await closeChat("alpha");
  await waitFor(() => expect(mocks.agentClose).toHaveBeenCalledWith("k1"));
  act(() => {
    listeners.agentEvent?.({
      sessionKey: "k1",
      event: { kind: "closed", reason: "closed by the user" },
    });
  });
  await waitFor(() => expect(screen.queryByRole("tab", { name: /alpha/ })).toBeNull());
  expect(mocks.agentStart).not.toHaveBeenCalled();

  await reopen();
  await waitFor(() =>
    expect(mocks.agentStart).toHaveBeenCalledWith(
      expect.objectContaining({ cwd: "/repo/alpha", resumeId: "id-1" }),
    ),
  );
  expect(mocks.agentStart).toHaveBeenCalledTimes(1);
  expect(await screen.findByRole("tab", { name: /alpha/ })).toBeInTheDocument();
});

test("closed_transcript_reopens", async () => {
  mocks.listSessions.mockResolvedValue([row("past-1", "Past work")]);
  render(<App />);
  fireEvent.click(await screen.findByRole("option", { name: /Past work/ }));
  await screen.findByRole("tab", { name: /Past work/ });

  await closeWithoutSession("Past work");
  await waitFor(() => expect(screen.queryByRole("tab", { name: /Past work/ })).toBeNull());

  await reopen();
  const back = await screen.findByRole("tab", { name: /Past work/ });
  await waitFor(() => expect(back).toHaveAttribute("aria-selected", "true"));
  expect(mocks.agentStart).not.toHaveBeenCalled();
});

test("stack_is_bounded_and_skips_terminals", async () => {
  mocks.ptyList.mockResolvedValue([{ id: "pty-1", sessionId: "s-1", exited: null }]);
  render(<App />);
  await screen.findByRole("tab", { name: /Terminal/ });
  await closeWithoutSession("Terminal");
  await waitFor(() => expect(screen.queryByRole("tab", { name: /Terminal/ })).toBeNull());
  expect(closedCount()).toBe(0);

  await reopen();
  await settle();
  expect(screen.queryByRole("tab", { name: /Terminal/ })).toBeNull();
  expect(mocks.ptyOpenShell).not.toHaveBeenCalled();
  expect(mocks.agentStart).not.toHaveBeenCalled();
  cleanup();

  expect(MAX_CLOSED).toBe(10);
  for (let n = 1; n <= 11; n++) {
    const tab: ClosedTab = { kind: "changes", key: `key-${n}`, cwd: "/repo/alpha" };
    pushClosed(tab);
  }
  expect(closedCount()).toBe(10);
  const popped: string[] = [];
  for (let t = popClosed(); t !== null; t = popClosed()) {
    if (t.kind === "changes") popped.push(t.key);
  }
  expect(popped).toEqual(Array.from({ length: 10 }, (_, i) => `key-${11 - i}`));
  expect(closedCount()).toBe(0);
  expect(popClosed()).toBeNull();
});

test("live_session_gets_its_tab_back", async () => {
  localStorage.setItem(
    LAYOUT_KEY,
    JSON.stringify({ panes: [{ tabs: ["chat:k1"], active: "chat:k1" }], focus: 0 }),
  );
  mocks.agentList.mockResolvedValue([alphaSession()]);
  render(<App />);
  await screen.findByRole("tab", { name: /alpha/ });
  const section = await screen.findByRole("region", { name: "Live sessions" });

  await closeChat("alpha");
  await waitFor(() => expect(screen.queryByRole("tab", { name: /alpha/ })).toBeNull());
  expect(within(section).getByLabelText(/alpha/)).toBeInTheDocument();

  await reopen();
  const back = await screen.findByRole("tab", { name: /alpha/ });
  await waitFor(() => expect(back).toHaveAttribute("aria-selected", "true"));
  await settle();
  expect(mocks.agentStart).not.toHaveBeenCalled();
  expect(screen.getAllByRole("tab", { name: /alpha/ })).toHaveLength(1);
});
