import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { sessionMarks, setSessionMarks } from "../../src/workspace/sessionMeta";
import { installMatchMedia, tauri } from "../theme/harness";
import { type LiveSession, listeners, live, mocks, resetApi } from "../workspace/helpers";

const notify = vi.hoisted(() => ({ notifyAttention: vi.fn(), setBadge: vi.fn() }));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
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

const seed = async (tabs: string[], active: string) => {
  localStorage.setItem(LAYOUT_KEY, JSON.stringify({ panes: [{ tabs, active }], focus: 0 }));
  mocks.agentList.mockResolvedValue([
    session("k1", "alpha", "id-1"),
    session("k2", "beta", "id-2"),
  ]);
  render(<App />);
  await screen.findByRole("tab", { name: /alpha/ });
  act(() => {
    window.dispatchEvent(new Event("focus"));
  });
};

const push = (sessionKey: string, event: Record<string, unknown>) =>
  act(() => {
    listeners.agentEvent?.({ sessionKey, event: event as { kind: string } });
  });

const turnEnd = { kind: "turnEnd", isError: false, durationMs: 5 };

const clearMarks = () => {
  for (const id of ["id-1", "id-2"]) setSessionMarks(id, { name: "", unread: false });
};

// The app loads notify lazily; loading it once here keeps each call inside the test that made it.
beforeAll(async () => {
  await import("../../src/notify");
});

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
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  clearMarks();
});

test("tabs_show_custom_names", async () => {
  mocks.listSessions.mockResolvedValue([row("id-1", "Past work")]);
  await seed(["chat:k1"], "chat:k1");
  fireEvent.click(await screen.findByRole("option", { name: /Past work/ }));
  await screen.findByRole("tab", { name: /Past work/ });

  act(() => setSessionMarks("id-1", { name: "Alpha work" }));
  await waitFor(() => expect(screen.getAllByRole("tab", { name: /Alpha work/ })).toHaveLength(2));
  expect(screen.queryByRole("tab", { name: /Past work/ })).toBeNull();
  expect(screen.queryByRole("tab", { name: /alpha/ })).toBeNull();

  act(() => setSessionMarks("id-1", { name: "" }));
  await waitFor(() => expect(screen.queryByRole("tab", { name: /Alpha work/ })).toBeNull());
  expect(screen.getByRole("tab", { name: /alpha/ })).toBeInTheDocument();
  expect(screen.getByRole("tab", { name: /Past work/ })).toBeInTheDocument();
});

test("finished_out_of_view_marks_unread", async () => {
  await seed(["chat:k1", "chat:k2"], "chat:k2");
  expect(screen.getByRole("tab", { name: /beta/ })).toHaveAttribute("aria-selected", "true");
  expect(sessionMarks("id-1")?.unread).toBeFalsy();

  push("k1", turnEnd);
  await waitFor(() => expect(sessionMarks("id-1")?.unread).toBe(true));
  expect(sessionMarks("id-2")?.unread).toBeFalsy();

  fireEvent.click(screen.getByRole("tab", { name: /alpha/ }));
  await waitFor(() => expect(sessionMarks("id-1")?.unread).toBeFalsy());
});

test("visible_finish_stays_read", async () => {
  await seed(["chat:k1", "chat:k2"], "chat:k1");
  expect(screen.getByRole("tab", { name: /alpha/ })).toHaveAttribute("aria-selected", "true");
  notify.notifyAttention.mockClear();

  push("k1", turnEnd);
  await act(async () => {
    await new Promise((r) => setTimeout(r, 50));
  });
  // A finish the user can see sets no attention mark, so nothing is notified.
  expect(notify.notifyAttention).not.toHaveBeenCalledWith(
    expect.stringContaining("alpha"),
    "finished",
    expect.anything(),
  );
  expect(sessionMarks("id-1")?.unread).toBeFalsy();
});

test("live_states_reach_the_sidebar", async () => {
  mocks.listSessions.mockResolvedValue([row("id-1", "Past work"), row("id-9", "Other work")]);
  await seed(["chat:k1", "chat:k2"], "chat:k2");
  await screen.findByRole("option", { name: /Other work/ });

  push("k1", {
    kind: "permissionRequest",
    requestId: "r1",
    toolName: "Bash",
    input: { command: "ls" },
    canAllowAlways: false,
  });
  await waitFor(() =>
    expect(screen.getByRole("tab", { name: /alpha/ })).toHaveAccessibleDescription(/Needs you/),
  );

  fireEvent.click(screen.getByRole("button", { name: "Filter: All" }));
  fireEvent.click(await screen.findByRole("menuitemradio", { name: "Needs you" }));
  await waitFor(() => expect(screen.queryByRole("option", { name: /Other work/ })).toBeNull());
  expect(screen.getByRole("option", { name: /Past work/ })).toBeInTheDocument();
});
