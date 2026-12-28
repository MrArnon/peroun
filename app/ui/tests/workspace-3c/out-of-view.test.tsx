import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import {
  markRead,
  markUnread,
  sessionMarks,
  setSessionMarks,
} from "../../src/workspace/sessionMeta";
import { installMatchMedia, tauri } from "../theme/harness";
import { type LiveSession, listeners, live, mocks, resetApi } from "../workspace/helpers";

const notify = vi.hoisted(() => ({ notifyAttention: vi.fn(), setBadge: vi.fn() }));
const hold = vi.hoisted(() => ({ gate: null as Promise<void> | null }));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/workspace/sessionMeta", async (original) => {
  const m = await original<typeof import("../../src/workspace/sessionMeta")>();
  const markUnread = (id: string) =>
    hold.gate ? hold.gate.then(() => m.markUnread(id)) : m.markUnread(id);
  return { ...m, markRead: vi.fn(m.markRead), markUnread: vi.fn(markUnread) };
});
vi.mock("../../src/notify", async (original) => ({
  ...(await original<object>()),
  ...notify,
}));

const LAYOUT_KEY = "peroun.workspace.layout";

const session = (key: string, name: string, id: string): LiveSession => ({
  ...live(key, `/repo/${name}`, "ready"),
  agentSessionId: id,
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

const seed = async (active: string) => {
  localStorage.setItem(
    LAYOUT_KEY,
    JSON.stringify({ panes: [{ tabs: ["chat:k1", "chat:k2"], active }], focus: 0 }),
  );
  mocks.agentList.mockResolvedValue([
    session("k1", "alpha", "id-1"),
    session("k2", "beta", "id-2"),
  ]);
  render(<App />);
  await screen.findByRole("tab", { name: /beta/ });
  act(() => {
    window.dispatchEvent(new Event("focus"));
  });
};

const push = (sessionKey: string, event: Record<string, unknown>) =>
  act(() => {
    listeners.agentEvent?.({ sessionKey, event: event as { kind: string } });
  });

const turnEnd = { kind: "turnEnd", isError: false, durationMs: 5 };

const settle = () =>
  act(async () => {
    await new Promise((r) => setTimeout(r, 50));
  });

const clearMarks = () => {
  for (const id of ["id-1", "id-2"]) setSessionMarks(id, { name: "", unread: false });
};

beforeEach(() => {
  localStorage.clear();
  clearMarks();
  resetApi();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
  notify.notifyAttention.mockReset().mockResolvedValue(undefined);
  notify.setBadge.mockReset().mockResolvedValue(undefined);
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  vi.spyOn(document, "hasFocus").mockReturnValue(true);
  vi.spyOn(navigator, "platform", "get").mockReturnValue("Win32");
});

afterEach(() => {
  hold.gate = null;
  cleanup();
  vi.restoreAllMocks();
  clearMarks();
});

test("transcript_in_front_keeps_the_finish_read", async () => {
  mocks.listSessions.mockResolvedValue([row("id-1", "Past work")]);
  await seed("chat:k2");
  fireEvent.click(await screen.findByRole("option", { name: /Past work/ }));
  const transcript = await screen.findByRole("tab", { name: /Past work/ });
  await waitFor(() => expect(transcript).toHaveAttribute("aria-selected", "true"));

  push("k1", turnEnd);
  await waitFor(() =>
    expect(notify.notifyAttention).toHaveBeenCalledWith(
      expect.stringContaining("alpha"),
      "finished",
      false,
      expect.any(String),
    ),
  );
  await settle();
  expect(sessionMarks("id-1")?.unread).toBeFalsy();
});

test("notification_uses_the_custom_name", async () => {
  setSessionMarks("id-1", { name: "Alpha work" });
  await seed("chat:k2");

  push("k1", turnEnd);
  await waitFor(() =>
    expect(notify.notifyAttention).toHaveBeenCalledWith(
      "Alpha work",
      "finished",
      false,
      expect.any(String),
    ),
  );
});

test("focus_message_box_falls_back_when_the_last_chat_closed", async () => {
  mocks.listSessions.mockResolvedValue([row("past-1", "Past work")]);
  await seed("chat:k1");
  fireEvent.click(await screen.findByRole("option", { name: /Past work/ }));
  const transcript = await screen.findByRole("tab", { name: /Past work/ });
  await waitFor(() => expect(transcript).toHaveAttribute("aria-selected", "true"));

  fireEvent.click(screen.getByRole("button", { name: "Close alpha" }));
  const confirm = await screen.findByRole("alertdialog", { name: "Close session?" });
  fireEvent.click(within(confirm).getByRole("button", { name: "Close session" }));
  await waitFor(() => expect(screen.queryByRole("tab", { name: /alpha/ })).toBeNull());

  act(() => {
    fireEvent.keyDown(document.body, { key: "l", code: "KeyL", ctrlKey: true });
  });
  const beta = screen.getByRole("tab", { name: /beta/ });
  await waitFor(() => expect(beta).toHaveAttribute("aria-selected", "true"));
  const panel = document.getElementById(beta.getAttribute("aria-controls") ?? "") as HTMLElement;
  await waitFor(() =>
    expect(within(panel).getByRole("textbox", { name: "Message" })).toHaveFocus(),
  );
});

test("seeing_a_read_session_writes_no_mark", async () => {
  await seed("chat:k1");
  await settle();
  vi.mocked(markRead).mockClear();

  fireEvent.click(screen.getByRole("tab", { name: /beta/ }));
  await settle();
  expect(markRead).not.toHaveBeenCalled();

  setSessionMarks("id-1", { unread: true });
  fireEvent.click(screen.getByRole("tab", { name: /alpha/ }));
  await waitFor(() => expect(sessionMarks("id-1")?.unread).toBeFalsy());
  expect(markRead).toHaveBeenCalledWith("id-1");
});

test("a_mark_still_loading_is_cleared_when_seen", async () => {
  await seed("chat:k2");
  await settle();
  let release = () => {};
  hold.gate = new Promise((r) => {
    release = r;
  });
  vi.mocked(markRead).mockClear();

  push("k1", turnEnd);
  await waitFor(() => expect(markUnread).toHaveBeenCalledWith("id-1"));
  fireEvent.click(screen.getByRole("tab", { name: /alpha/ }));
  await settle();
  release();

  await waitFor(() => expect(markRead).toHaveBeenCalledWith("id-1"));
  await settle();
  expect(sessionMarks("id-1")?.unread).toBeFalsy();
});
