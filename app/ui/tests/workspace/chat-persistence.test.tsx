import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { listeners, live, mocks, resetApi } from "./helpers";

vi.mock("@xterm/xterm", async () => (await import("./helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("./helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("./helpers")).createApiMock());

beforeEach(() => {
  localStorage.clear();
  resetApi();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
});

afterEach(cleanup);

const ask = {
  kind: "permissionRequest",
  requestId: "r1",
  toolName: "Bash",
  input: { command: "ls" },
  canAllowAlways: false,
};

const push = (sessionKey: string, event: Record<string, unknown>, seq?: number) =>
  act(() => {
    listeners.agentEvent?.({ sessionKey, event: event as { kind: string }, ...{ seq } });
  });

test("closing_a_pane_keeps_the_chat_and_its_pending_card", async () => {
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "ready")]);
  render(<App />);
  await screen.findByRole("tab", { name: /alpha/ });
  push("k1", { kind: "textDelta", messageId: "m1", text: "kept reply" }, 1);
  push("k1", ask, 2);
  expect(await screen.findByText("kept reply")).toBeInTheDocument();

  fireEvent.click(screen.getByRole("button", { name: "Split" }));
  await screen.findByRole("region", { name: "Pane 2" });
  fireEvent.click(screen.getByRole("button", { name: "Close pane 1" }));
  await waitFor(() => expect(screen.queryByRole("region", { name: "Pane 2" })).toBeNull());

  fireEvent.click(screen.getByRole("tab", { name: /alpha/ }));
  expect(await screen.findByText("kept reply")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Allow once" })).toBeEnabled();
});

test("reload_replays_the_host_history", async () => {
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "waiting")]);
  mocks.agentHistory.mockResolvedValue([
    { seq: 1, event: { kind: "userPrompt", text: "earlier prompt" } },
    { seq: 2, event: ask },
  ]);
  render(<App />);
  expect(await screen.findByText("earlier prompt")).toBeInTheDocument();
  expect(mocks.agentHistory).toHaveBeenCalledWith("k1");
  expect(screen.getByRole("button", { name: "Allow once" })).toBeEnabled();
  expect(screen.getByRole("button", { name: "Interrupt" })).toBeInTheDocument();
});

test("failed_history_still_offers_interrupt_for_a_busy_session", async () => {
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "running")]);
  mocks.agentHistory.mockRejectedValue(new Error("no history"));
  render(<App />);
  expect(await screen.findByRole("button", { name: "Interrupt" })).toBeInTheDocument();
});

test("closed_session_shows_reason_and_restarts_with_same_folder_and_profile", async () => {
  mocks.agentList.mockResolvedValue([
    { ...live("k1", "/work/alpha", "ready"), agentSessionId: "agent-1", profileId: "p1" },
  ]);
  mocks.agentStart.mockResolvedValue("k2");
  render(<App />);
  await screen.findByRole("tab", { name: /alpha/ });
  push("k1", { kind: "textDelta", messageId: "m1", text: "before the crash" }, 1);
  push("k1", { kind: "closed", reason: "agent process exited" }, 2);
  expect(await screen.findByText("Session closed: agent process exited")).toBeInTheDocument();

  fireEvent.click(screen.getByRole("button", { name: "Restart session" }));
  await waitFor(() =>
    expect(mocks.agentStart).toHaveBeenCalledWith(
      expect.objectContaining({
        cwd: "/work/alpha",
        resumeId: "agent-1",
        profileId: "p1",
      }),
    ),
  );
  expect(await screen.findByText("Session restarted")).toBeInTheDocument();
  expect(screen.getByText("before the crash")).toBeInTheDocument();
  expect(screen.getAllByRole("tab", { name: /alpha/ })).toHaveLength(1);
  expect(screen.getByRole("textbox", { name: "Message" })).toBeEnabled();
  push("k2", { kind: "notice", text: "from the new session" }, 3);
  expect(await screen.findByText("from the new session")).toBeInTheDocument();
});

test("no_restart_without_an_agent_session_id", async () => {
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "starting")]);
  render(<App />);
  await screen.findByRole("tab", { name: /alpha/ });
  push("k1", { kind: "closed", reason: "early" }, 1);
  await screen.findByText("Session closed: early");
  expect(screen.queryByRole("button", { name: "Restart session" })).toBeNull();
});

test("continue_in_chat_uses_the_project_folder", async () => {
  mocks.listSessions.mockResolvedValue([
    {
      id: "past-1",
      parentId: null,
      title: "Past work",
      cwd: "/work/alpha/sub",
      projectCwd: "/work/alpha",
      gitBranch: null,
      updatedMs: 100,
      userMessages: 1,
      childCount: 0,
    },
  ]);
  render(<App />);
  fireEvent.click(await screen.findByRole("option", { name: "Past work" }));
  fireEvent.click(await screen.findByRole("button", { name: "Continue in chat" }));
  await waitFor(() =>
    expect(mocks.agentStart).toHaveBeenCalledWith(
      expect.objectContaining({ cwd: "/work/alpha", resumeId: "past-1" }),
    ),
  );
  const pane = screen.getByRole("region", { name: "Pane 1" });
  expect(within(pane).queryByRole("alert")).toBeNull();
});

test("restart_uses_the_agent_session_id_learned_from_ready", async () => {
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "starting")]);
  mocks.agentStart.mockResolvedValue("k2");
  render(<App />);
  await screen.findByRole("tab", { name: /alpha/ });
  push(
    "k1",
    {
      kind: "ready",
      agentSessionId: "agent-9",
      model: "m",
      permissionMode: "default",
      cwd: "/work/alpha",
      mcpServers: [],
      slashCommands: [],
    },
    1,
  );
  push("k1", { kind: "closed", reason: "agent process exited" }, 2);
  fireEvent.click(await screen.findByRole("button", { name: "Restart session" }));
  await waitFor(() =>
    expect(mocks.agentStart).toHaveBeenCalledWith(
      expect.objectContaining({ cwd: "/work/alpha", resumeId: "agent-9" }),
    ),
  );
});

test("failed_restart_shows_the_error", async () => {
  mocks.agentList.mockResolvedValue([
    { ...live("k1", "/work/alpha", "ready"), agentSessionId: "agent-1" },
  ]);
  mocks.agentStart.mockRejectedValue(new Error("Claude Code not found"));
  render(<App />);
  await screen.findByRole("tab", { name: /alpha/ });
  push("k1", { kind: "closed", reason: "agent process exited" }, 1);
  fireEvent.click(await screen.findByRole("button", { name: "Restart session" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("Claude Code not found");
});
