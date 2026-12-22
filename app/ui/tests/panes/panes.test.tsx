import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { installMatchMedia, resetEnvironment } from "../theme/harness";
import { listeners, live, mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const LAYOUT_KEY = "peroun.workspace.layout";

beforeEach(() => {
  resetEnvironment();
  installMatchMedia(false);
  resetApi();
});

afterEach(cleanup);

const row = (id: string, title: string, updatedMs: number) => ({
  id,
  parentId: null,
  title,
  cwd: "/work/alpha",
  gitBranch: null,
  updatedMs,
  userMessages: 1,
  childCount: 0,
});

const sessionTabs = (name: RegExp) => screen.queryAllByRole("tab", { name });

const push = (sessionKey: string, event: Record<string, unknown>) =>
  act(() => {
    listeners.agentEvent?.({ sessionKey, event: event as { kind: string } });
  });

const hasDot = (tab: HTMLElement) =>
  within(tab).queryByLabelText("New activity") !== null ||
  within(tab).queryByTitle("New activity") !== null ||
  within(tab).queryByText("New activity") !== null ||
  (tab.getAttribute("aria-description") ?? "").includes("New activity");

const iconOf = (tab: HTMLElement) => {
  const icon = tab.querySelector("svg, img, [data-icon], [class*='icon']");
  return icon ? icon.outerHTML : null;
};

test("transcripts_open_as_tabs_and_refocus", async () => {
  mocks.listSessions.mockResolvedValue([
    row("s1", "First work", 200),
    row("s2", "Second work", 100),
  ]);
  render(<App />);
  fireEvent.click(await screen.findByRole("option", { name: /First work/ }));
  await waitFor(() => expect(sessionTabs(/First work/)).toHaveLength(1));
  fireEvent.click(await screen.findByRole("option", { name: /Second work/ }));
  await waitFor(() => expect(sessionTabs(/Second work/)).toHaveLength(1));
  expect(sessionTabs(/First work/)).toHaveLength(1);
  expect(sessionTabs(/Second work/)[0]).toHaveAttribute("aria-selected", "true");

  fireEvent.click(screen.getByRole("option", { name: /First work/ }));
  await waitFor(() =>
    expect(sessionTabs(/First work/)[0]).toHaveAttribute("aria-selected", "true"),
  );
  expect(sessionTabs(/First work/)).toHaveLength(1);
  expect(sessionTabs(/Second work/)).toHaveLength(1);
});

test("tab_icons_by_kind", async () => {
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "ready")]);
  mocks.ptyList.mockResolvedValue([{ id: "pty-1", sessionId: "s-1", exited: null }]);
  mocks.listSessions.mockResolvedValue([row("s1", "Past work", 200)]);
  render(<App />);
  fireEvent.click(await screen.findByRole("option", { name: /Past work/ }));
  const chat = await screen.findByRole("tab", { name: /alpha/ });
  const transcript = await screen.findByRole("tab", { name: /Past work/ });
  const terminal = await screen.findByRole("tab", { name: /Terminal/ });
  const icons = [chat, transcript, terminal].map(iconOf);
  for (const icon of icons) expect(icon).not.toBeNull();
  expect(new Set(icons).size).toBe(3);
});

test("unseen_dot_set_and_cleared", async () => {
  mocks.agentList.mockResolvedValue([
    live("k1", "/work/alpha", "ready"),
    live("k2", "/work/beta", "ready"),
  ]);
  render(<App />);
  const alpha = await screen.findByRole("tab", { name: /alpha/ });
  const beta = await screen.findByRole("tab", { name: /beta/ });
  fireEvent.click(alpha);
  await waitFor(() => expect(alpha).toHaveAttribute("aria-selected", "true"));
  expect(hasDot(beta)).toBe(false);

  push("k1", { kind: "textDelta", messageId: "m1", text: "x" });
  expect(hasDot(alpha)).toBe(false);

  push("k2", { kind: "textDelta", messageId: "m2", text: "hi" });
  await waitFor(() => expect(hasDot(beta)).toBe(true));
  expect(hasDot(alpha)).toBe(false);

  fireEvent.click(beta);
  await waitFor(() => expect(hasDot(beta)).toBe(false));

  fireEvent.click(alpha);
  push("k2", { kind: "turnEnd", isError: false, durationMs: 5 });
  await waitFor(() => expect(hasDot(beta)).toBe(true));
});

test("last_tab_close_closes_pane_unless_only", async () => {
  localStorage.setItem(
    LAYOUT_KEY,
    JSON.stringify({
      panes: [
        { tabs: ["chat:k1"], active: "chat:k1" },
        { tabs: ["chat:k2"], active: "chat:k2" },
      ],
      focus: 0,
    }),
  );
  mocks.agentList.mockResolvedValue([
    live("k1", "/work/alpha", "ready"),
    live("k2", "/work/beta", "ready"),
  ]);
  render(<App />);
  const pane2 = await screen.findByRole("region", { name: "Pane 2" });
  fireEvent.click(within(pane2).getByRole("button", { name: "Close beta" }));
  const confirm = await screen.findByRole("alertdialog", { name: "Close session?" });
  fireEvent.click(within(confirm).getByRole("button", { name: "Close session" }));
  await waitFor(() =>
    expect(screen.queryByRole("region", { name: "Pane 2" })).not.toBeInTheDocument(),
  );
  expect(screen.getByRole("region", { name: "Pane 1" })).toBeInTheDocument();

  const pane1 = screen.getByRole("region", { name: "Pane 1" });
  fireEvent.click(within(pane1).getByRole("button", { name: "Close alpha" }));
  const again = await screen.findByRole("alertdialog", { name: "Close session?" });
  fireEvent.click(within(again).getByRole("button", { name: "Close session" }));
  await waitFor(() => expect(mocks.agentClose).toHaveBeenCalledWith("k1"));
  expect(screen.getAllByRole("region", { name: /^Pane \d$/ })).toHaveLength(1);
});

test("empty_pane_actions", async () => {
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "ready")]);
  render(<App />);
  await screen.findByRole("tab", { name: /alpha/ });
  fireEvent.click(screen.getByRole("button", { name: "Split" }));
  const pane2 = await screen.findByRole("region", { name: "Pane 2" });
  expect(within(pane2).getByRole("heading", { name: "This pane is empty" })).toBeInTheDocument();
  expect(within(pane2).getByRole("button", { name: "New session" })).toBeEnabled();
  const move = within(pane2).getByRole("button", { name: "Move the current tab here" });
  expect(move).toBeEnabled();

  fireEvent.click(within(pane2).getByRole("button", { name: "New session" }));
  const dialog = await screen.findByRole("dialog", { name: "New session" });
  fireEvent.keyDown(dialog, { key: "Escape" });
  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());

  fireEvent.click(
    within(screen.getByRole("region", { name: "Pane 2" })).getByRole("button", {
      name: "Move the current tab here",
    }),
  );
  await waitFor(() =>
    expect(
      within(screen.getByRole("region", { name: "Pane 2" })).getAllByRole("tab").length,
    ).toBeGreaterThanOrEqual(1),
  );
  expect(screen.queryByRole("heading", { name: "This pane is empty" })).not.toBeInTheDocument();
});

test("app_empty_state_lists_recent", async () => {
  localStorage.setItem(
    LAYOUT_KEY,
    JSON.stringify({ panes: [{ tabs: [], active: null }], focus: 0 }),
  );
  mocks.listSessions.mockResolvedValue(
    [1, 2, 3, 4, 5, 6].map((n) => row(`s${n}`, `Recent ${n}`, n * 100)),
  );
  render(<App />);
  expect(await screen.findByRole("heading", { name: "No sessions open" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "New session" })).toBeInTheDocument();
  const opener = screen.getByRole("button", { name: "Open a recent session" });
  if (screen.queryAllByRole("button", { name: /Recent \d/ }).length === 0) fireEvent.click(opener);
  const items = await screen.findAllByRole("button", { name: /Recent \d/ });
  const names = items.map((b) => b.textContent ?? "");
  expect(names).toHaveLength(5);
  expect(names.some((n) => n.includes("Recent 6"))).toBe(true);
  expect(names.some((n) => n.includes("Recent 1"))).toBe(false);
});

test("old_layout_loads", async () => {
  localStorage.setItem(
    LAYOUT_KEY,
    JSON.stringify({
      panes: [
        { tabs: ["transcript", "chat:k1", "chat:gone"], active: "chat:k1", legacyFlag: true },
        { tabs: ["chat:k2"], active: "chat:k2", width: 300 },
      ],
      focus: 1,
      version: "0.2.0",
      sidebar: { open: true },
    }),
  );
  mocks.agentList.mockResolvedValue([
    live("k1", "/work/alpha", "ready"),
    live("k2", "/work/beta", "ready"),
  ]);
  render(<App />);
  const pane1 = await screen.findByRole("region", { name: "Pane 1" });
  const pane2 = screen.getByRole("region", { name: "Pane 2" });
  expect(within(pane1).getByRole("tab", { name: /alpha/, selected: true })).toBeInTheDocument();
  expect(within(pane2).getByRole("tab", { name: /beta/ })).toBeInTheDocument();
  expect(screen.queryByRole("tab", { name: /gone/ })).not.toBeInTheDocument();
  cleanup();

  localStorage.setItem(LAYOUT_KEY, JSON.stringify({ panes: "nonsense", focus: "x" }));
  mocks.agentList.mockResolvedValue([]);
  render(<App />);
  await screen.findByRole("region", { name: "Pane 1" });
  expect(screen.getAllByRole("region", { name: /^Pane \d$/ })).toHaveLength(1);
});
