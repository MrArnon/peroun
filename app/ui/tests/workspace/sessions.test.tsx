import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { live, mocks, resetApi } from "./helpers";

vi.mock("@xterm/xterm", async () => (await import("./helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("./helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("./helpers")).createApiMock());

beforeEach(() => {
  resetApi();
});

afterEach(cleanup);

const selectByName = (name: string, value: string) => {
  fireEvent.change(screen.getByRole("combobox", { name }), { target: { value } });
};

const openDialog = async () => {
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "New session" }));
  return screen.findByRole("dialog", { name: "New session" });
};

test("live_section_lists_sessions_with_status", async () => {
  mocks.agentList.mockResolvedValue([
    live("k1", "/work/alpha", "starting"),
    live("k2", "/work/beta", "ready"),
    live("k3", "/work/gamma", "running"),
    live("k4", "/work/delta", "waiting"),
    live("k5", "/work/omega", "closed"),
  ]);
  render(<App />);
  await screen.findByRole("heading", { name: "Live" });
  for (const label of [
    "alpha — Starting",
    "beta — Ready",
    "gamma — Running",
    "delta — Needs you",
    "omega — Closed",
  ]) {
    expect(await screen.findByLabelText(label)).toBeInTheDocument();
  }
});

test("new_session_dialog_starts_session", async () => {
  mocks.knownRepos.mockResolvedValue(["/work/newest", "/work/older"]);
  const dialog = await openDialog();
  await within(dialog).findByRole("option", { name: "/work/older" });

  const mode = within(dialog).getByRole("combobox", { name: "Permission mode" });
  const options = within(mode).getAllByRole("option");
  expect(options[0]).toHaveTextContent("Use my settings");

  fireEvent.click(within(dialog).getByRole("button", { name: "Start" }));
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalledTimes(1));
  const req = mocks.agentStart.mock.calls[0][0] as Record<string, unknown>;
  expect(req.cwd).toBe("/work/newest");
  expect("permissionMode" in req).toBe(false);
  expect("profileId" in req).toBe(false);
  expect("resumeId" in req).toBe(false);
  expect(mocks.worktreeCreate).not.toHaveBeenCalled();
});

test("continue_in_chat_resumes", async () => {
  mocks.listSessions.mockResolvedValue([
    {
      id: "past-1",
      parentId: null,
      title: "Past work",
      cwd: "/work/alpha",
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
    expect(mocks.agentStart).toHaveBeenCalledWith({ cwd: "/work/alpha", resumeId: "past-1" }),
  );
});

test("command_error_shows_alert", async () => {
  mocks.agentStart.mockRejectedValue(new Error("claude not found"));
  const dialog = await openDialog();
  await within(dialog).findByRole("button", { name: "Start" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Start" }));
  const alert = await screen.findByRole("alert");
  expect(alert).toHaveTextContent("claude not found");
  expect(screen.getByRole("region", { name: "Pane 1" })).toContainElement(alert);
});
