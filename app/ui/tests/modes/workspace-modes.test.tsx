import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { listeners, live, mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

const KEY = "peroun.defaultMode";

const renderApp = async () => {
  const mod = await import("../../src/App");
  const App = mod.default;
  return render(<App />);
};

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  mocks.knownRepos.mockResolvedValue(["/work/alpha"]);
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

const startFromDialog = async () => {
  fireEvent.click(await screen.findByRole("button", { name: "New session" }));
  const dialog = await screen.findByRole("dialog", { name: "New session" });
  await within(dialog).findByRole("option", { name: "/work/alpha" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Start" }));
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalledTimes(1));
  return mocks.agentStart.mock.calls[0][0] as Record<string, unknown>;
};

const openSettings = () =>
  fireEvent.click(
    within(screen.getByRole("navigation", { name: "Activity" })).getByRole("button", {
      name: "Settings",
    }),
  );

const readyEvent = (permissionMode: string) => ({
  kind: "ready",
  agentSessionId: "a1",
  model: "m",
  permissionMode,
  cwd: "/work/alpha",
  mcpServers: [],
  slashCommands: [],
});

const pastSession = {
  id: "past-1",
  parentId: null,
  title: "Past work",
  cwd: "/work/alpha",
  gitBranch: null,
  updatedMs: 100,
  userMessages: 1,
  childCount: 0,
};

const continueInChat = async () => {
  mocks.listSessions.mockResolvedValue([pastSession]);
  await renderApp();
  fireEvent.click(await screen.findByRole("option", { name: "Past work" }));
  fireEvent.click(await screen.findByRole("button", { name: "Continue in chat" }));
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalledTimes(1));
  return mocks.agentStart.mock.calls[0][0] as Record<string, unknown>;
};

test("new_session_starts_in_default_mode", async () => {
  await renderApp();
  const req = await startFromDialog();
  expect(req.cwd).toBe("/work/alpha");
  expect(req.permissionMode).toBe("auto");
});

test("new_session_follows_the_settings_choice", async () => {
  await renderApp();
  openSettings();
  const settings = screen.getByRole("complementary", { name: "Settings" });
  expect(await within(settings).findByRole("heading", { name: "Sessions" })).toBeInTheDocument();
  const select = within(settings).getByRole("combobox", {
    name: "Default mode for new sessions",
  }) as HTMLSelectElement;
  expect(select.value).toBe("auto");
  expect(Array.from(select.options).map((o) => [o.textContent, o.value])).toEqual([
    ["Auto", "auto"],
    ["Plan", "plan"],
    ["Accept edits", "acceptEdits"],
    ["Manual", "default"],
    ["Use my agent settings", "settings"],
  ]);

  fireEvent.change(select, { target: { value: "plan" } });
  expect(localStorage.getItem(KEY)).toBe("plan");

  fireEvent.click(
    within(screen.getByRole("navigation", { name: "Activity" })).getByRole("button", {
      name: "Sessions",
    }),
  );
  const req = await startFromDialog();
  expect(req.permissionMode).toBe("plan");
});

test("new_session_omits_the_mode_for_my_claude_settings", async () => {
  localStorage.setItem(KEY, "settings");
  await renderApp();
  const req = await startFromDialog();
  expect("permissionMode" in req).toBe(false);
});

test("resume_starts_in_default_mode", async () => {
  const req = await continueInChat();
  expect(req.cwd).toBe("/work/alpha");
  expect(req.resumeId).toBe("past-1");
  expect(req.permissionMode).toBe("auto");
});

test("resume_follows_a_stored_default", async () => {
  localStorage.setItem(KEY, "acceptEdits");
  const req = await continueInChat();
  expect(req.permissionMode).toBe("acceptEdits");
});

test("resume_omits_the_mode_for_my_claude_settings", async () => {
  localStorage.setItem(KEY, "settings");
  const req = await continueInChat();
  expect("permissionMode" in req).toBe(false);
});

test("pill_marks_a_mode_that_came_from_settings", async () => {
  localStorage.setItem(KEY, "settings");
  await renderApp();
  await startFromDialog();
  await screen.findByRole("tab", { name: /alpha/ });
  act(() => {
    listeners.agentEvent?.({ sessionKey: "key-new", event: readyEvent("default") as never });
  });
  expect(
    await screen.findByRole("button", { name: "Mode: Manual (from your settings)" }),
  ).toBeInTheDocument();
});

test("pill_has_no_settings_note_for_a_requested_mode", async () => {
  await renderApp();
  await startFromDialog();
  await screen.findByRole("tab", { name: /alpha/ });
  act(() => {
    listeners.agentEvent?.({ sessionKey: "key-new", event: readyEvent("auto") as never });
  });
  expect(await screen.findByRole("button", { name: "Mode: Auto" })).toBeInTheDocument();
});

test("header_and_status_bar_have_no_mode", async () => {
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "ready")]);
  await renderApp();
  await screen.findByRole("tab", { name: /alpha/ });
  act(() => {
    listeners.agentEvent?.({ sessionKey: "k1", event: readyEvent("plan") as never });
  });
  await screen.findByRole("button", { name: "Mode: Plan" });

  expect(screen.queryByRole("combobox", { name: "Permission mode" })).not.toBeInTheDocument();
  const footer = screen.getByRole("contentinfo");
  expect(footer).not.toHaveTextContent(/\b(plan|auto|manual|accept edits|dontAsk|acceptEdits)\b/i);
  expect(within(footer).queryByText(/mode/i)).not.toBeInTheDocument();
  expect(screen.getAllByRole("button", { name: /^Mode: / })).toHaveLength(1);
});
