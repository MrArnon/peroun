import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { listeners, live, mocks, resetApi } from "../workspace/helpers";

const notify = vi.hoisted(() => ({ notifyAttention: vi.fn(), setBadge: vi.fn() }));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/notify", async (original) => ({
  ...(await original<object>()),
  ...notify,
}));

// Load the mocked api once so its factory does not reset mocks seeded inside the first test.
await import("../../src/api");

const LAYOUT_KEY = "peroun.workspace.layout";
const SETTING = "peroun.notifications";

const renderApp = async () => {
  const mod = (await import("../../src/App")) as { default: ComponentType };
  const App = mod.default;
  return render(<App />);
};

const ask = (requestId: string) => ({
  kind: "permissionRequest",
  requestId,
  toolName: "Bash",
  input: { command: "ls" },
  canAllowAlways: false,
});

const push = (sessionKey: string, event: Record<string, unknown>) =>
  act(() => {
    listeners.agentEvent?.({ sessionKey, event: event as { kind: string } });
  });

const turnEnd = { kind: "turnEnd", isError: false, durationMs: 5 };

const seed = async (...extra: [string, string][]) => {
  localStorage.setItem(
    LAYOUT_KEY,
    JSON.stringify({
      panes: [
        {
          tabs: ["chat:k1", "chat:k2", ...extra.map(([k]) => `chat:${k}`)],
          active: "chat:k1",
        },
      ],
      focus: 0,
    }),
  );
  mocks.agentList.mockResolvedValue([
    live("k1", "/work/alpha", "ready"),
    live("k2", "/work/beta", "ready"),
    ...extra.map(([k, name]) => live(k, `/work/${name}`, "ready")),
  ]);
  await renderApp();
  await screen.findByRole("tab", { name: /alpha/ });
  await screen.findByRole("tab", { name: /beta/ });
};

const tab = (name: RegExp) => screen.getByRole("tab", { name });
const footer = () => within(screen.getByRole("contentinfo"));

beforeEach(() => {
  resetApi();
  localStorage.clear();
  notify.notifyAttention.mockReset().mockResolvedValue(undefined);
  notify.setBadge.mockReset().mockResolvedValue(undefined);
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("tab_shows_marker_label", async () => {
  await seed();
  expect(tab(/beta/)).not.toHaveAccessibleDescription(/Needs you|Finished|Failed/);

  push("k2", ask("r1"));
  await waitFor(() => expect(tab(/beta/)).toHaveAccessibleDescription(/Needs you/));
  expect(tab(/alpha/)).not.toHaveAccessibleDescription(/Needs you|Finished|Failed/);

  push("k2", { kind: "answered", requestId: "r1", summary: "Allowed once" });
  push("k2", turnEnd);
  await waitFor(() => expect(tab(/beta/)).toHaveAccessibleDescription(/Finished/));

  fireEvent.click(tab(/beta/));
  await waitFor(() =>
    expect(tab(/beta/)).not.toHaveAccessibleDescription(/Needs you|Finished|Failed/),
  );

  push("k1", { kind: "closed", reason: "agent process exited" });
  push("k2", { kind: "closed", reason: "agent process exited" });
  fireEvent.click(tab(/alpha/));
  await waitFor(() => expect(tab(/alpha/)).not.toHaveAccessibleDescription(/Failed/));
});

test("tab_marker_failed_label", async () => {
  await seed();
  push("k2", { kind: "turnEnd", isError: true, durationMs: 5 });
  await waitFor(() => expect(tab(/beta/)).toHaveAccessibleDescription(/Failed/));
});

test("live_row_shows_state_label", async () => {
  await seed();
  const section = await screen.findByRole("region", { name: "Live sessions" });
  expect(section).not.toHaveTextContent(/Needs you|Finished|Failed/);

  push("k2", ask("r1"));
  await waitFor(() => expect(section).toHaveTextContent("Needs you"));

  push("k2", { kind: "answered", requestId: "r1", summary: "Allowed once" });
  push("k2", turnEnd);
  await waitFor(() => expect(section).toHaveTextContent("Finished"));
  expect(section).not.toHaveTextContent("Needs you");

  push("k2", { kind: "turnEnd", isError: true, durationMs: 5 });
  await waitFor(() => expect(section).toHaveTextContent("Failed"));
});

test("status_bar_counts_and_focuses_first", async () => {
  await seed(["k3", "gamma"]);
  expect(footer().queryByRole("button", { name: /need you$/ })).not.toBeInTheDocument();

  push("k3", ask("r3"));
  const one = await footer().findByRole("button", { name: "1 need you" });
  expect(one).toBeInTheDocument();

  push("k2", ask("r2"));
  const two = await footer().findByRole("button", { name: "2 need you" });
  expect(tab(/alpha/)).toHaveAttribute("aria-selected", "true");

  fireEvent.click(two);
  await waitFor(() => expect(tab(/gamma/)).toHaveAttribute("aria-selected", "true"));

  push("k2", { kind: "answered", requestId: "r2", summary: "Allowed once" });
  push("k3", { kind: "answered", requestId: "r3", summary: "Allowed once" });
  await waitFor(() =>
    expect(footer().queryByRole("button", { name: /need you$/ })).not.toBeInTheDocument(),
  );
});

test("notification_fires_for_hidden_session_with_title_and_state", async () => {
  await seed();
  push("k2", ask("r1"));
  await waitFor(() =>
    expect(notify.notifyAttention).toHaveBeenCalledWith(
      expect.stringContaining("beta"),
      "needsYou",
      false,
      "k2",
    ),
  );
  push("k2", { kind: "answered", requestId: "r1", summary: "Allowed once" });
  push("k2", turnEnd);
  await waitFor(() =>
    expect(notify.notifyAttention).toHaveBeenCalledWith(
      expect.stringContaining("beta"),
      "finished",
      false,
      "k2",
    ),
  );
});

test("notification_body_has_no_agent_text", async () => {
  const secret = "ZEBRA-QUOKKA-7731-synthetic";
  await seed();
  push("k2", { kind: "userPrompt", text: `please handle ${secret}` });
  push("k2", { kind: "textDelta", messageId: "m1", text: `assistant says ${secret}` });
  push("k2", {
    kind: "assistantMessage",
    messageId: "m2",
    blocks: [
      { type: "text", text: `final ${secret}` },
      { type: "toolUse", id: "t1", name: "Bash", input: { command: `echo ${secret}` } },
    ],
  });
  push("k2", {
    kind: "toolResult",
    toolUseId: "t1",
    content: `output ${secret}`,
    isError: false,
  });
  push("k2", turnEnd);

  await waitFor(() =>
    expect(notify.notifyAttention).toHaveBeenCalledWith(
      expect.stringContaining("beta"),
      "finished",
      false,
      "k2",
    ),
  );
  expect(notify.notifyAttention.mock.calls.length).toBeGreaterThan(0);
  expect(JSON.stringify(notify.notifyAttention.mock.calls)).not.toContain(secret);
});

test("badge_counts_needs_you", async () => {
  await seed(["k3", "gamma"]);
  push("k2", ask("r2"));
  await waitFor(() => expect(notify.setBadge).toHaveBeenLastCalledWith(1));
  push("k3", ask("r3"));
  await waitFor(() => expect(notify.setBadge).toHaveBeenLastCalledWith(2));
  push("k2", { kind: "answered", requestId: "r2", summary: "Allowed once" });
  await waitFor(() => expect(notify.setBadge).toHaveBeenLastCalledWith(1));
  push("k3", { kind: "requestCancelled", requestId: "r3" });
  await waitFor(() => expect(notify.setBadge).toHaveBeenLastCalledWith(0));
});

test("settings_toggle_persists", async () => {
  await seed();
  const openSettings = () =>
    fireEvent.click(
      within(screen.getByRole("navigation", { name: "Activity" })).getByRole("button", {
        name: "Settings",
      }),
    );
  openSettings();
  const sidebar = screen.getByRole("complementary", { name: "Settings" });
  expect(
    await within(sidebar).findByRole("heading", { name: "Notifications" }),
  ).toBeInTheDocument();
  const box = within(sidebar).getByRole("checkbox", {
    name: "Notify me when a session needs me or finishes",
  });
  expect(box).toBeChecked();

  fireEvent.click(box);
  expect(box).not.toBeChecked();
  const stored = localStorage.getItem(SETTING);
  expect(stored).not.toBeNull();

  cleanup();
  await renderApp();
  openSettings();
  const again = within(screen.getByRole("complementary", { name: "Settings" })).getByRole(
    "checkbox",
    { name: "Notify me when a session needs me or finishes" },
  );
  expect(again).not.toBeChecked();

  fireEvent.click(again);
  expect(again).toBeChecked();
  expect(localStorage.getItem(SETTING)).not.toBe(stored);
});
