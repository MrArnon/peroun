import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { listeners, live, mocks, resetApi } from "./helpers";

vi.mock("@xterm/xterm", async () => (await import("./helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("./helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("./helpers")).createApiMock());

const LAYOUT_KEY = "peroun.workspace.layout";

beforeEach(() => {
  resetApi();
  localStorage.clear();
});

afterEach(cleanup);

const openDialog = async () => {
  fireEvent.click(await screen.findByRole("button", { name: "New session" }));
  return screen.findByRole("dialog", { name: "New session" });
};

test("layout_is_restored_and_stale_entries_dropped", async () => {
  localStorage.setItem(
    LAYOUT_KEY,
    JSON.stringify({
      panes: [
        { tabs: ["transcript", "chat:k1", "chat:gone"], active: "chat:k1" },
        { tabs: ["chat:k2"], active: "chat:k2" },
      ],
      focus: 1,
    }),
  );
  mocks.agentList.mockResolvedValue([
    live("k1", "/work/alpha", "ready"),
    live("k2", "/work/beta", "ready"),
    live("k3", "/work/gamma", "ready"),
  ]);
  render(<App />);
  const pane2 = await screen.findByRole("region", { name: "Pane 2" });
  expect(within(pane2).getByRole("tab", { name: /beta/ })).toBeInTheDocument();
  const pane1 = screen.getByRole("region", { name: "Pane 1" });
  expect(within(pane1).getByRole("tab", { name: /alpha/, selected: true })).toBeInTheDocument();
  expect(screen.queryByRole("tab", { name: /gone/ })).not.toBeInTheDocument();
  expect(within(pane2).getByRole("tab", { name: /gamma/ })).toBeInTheDocument();
});

test("layout_is_saved_after_a_split", async () => {
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "Split" }));
  await waitFor(() => {
    const saved = JSON.parse(localStorage.getItem(LAYOUT_KEY) ?? "null");
    expect(saved.panes).toHaveLength(2);
  });
});

test("start_is_disabled_until_worktree_fields_are_filled", async () => {
  mocks.knownRepos.mockResolvedValue(["/work/a"]);
  mocks.worktreeRule.mockResolvedValue({ requiresTicket: true });
  render(<App />);
  const dialog = await openDialog();
  await within(dialog).findByRole("option", { name: "/work/a" });
  const start = within(dialog).getByRole("button", { name: "Start" });
  expect(start).toBeEnabled();

  fireEvent.click(within(dialog).getByRole("checkbox", { name: "Use a worktree" }));
  expect(start).toBeDisabled();
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Description" }), {
    target: { value: "fix it" },
  });
  const ticket = await within(dialog).findByRole("textbox", { name: "Ticket" });
  expect(start).toBeDisabled();
  fireEvent.change(ticket, { target: { value: "AB-1" } });
  expect(start).toBeEnabled();
});

test("start_is_disabled_for_an_empty_chosen_folder", async () => {
  mocks.knownRepos.mockResolvedValue(["/work/a"]);
  render(<App />);
  const dialog = await openDialog();
  await within(dialog).findByRole("option", { name: "/work/a" });
  fireEvent.change(within(dialog).getByRole("combobox", { name: "Repository" }), {
    target: { value: "\u0000choose" },
  });
  expect(within(dialog).getByRole("button", { name: "Start" })).toBeDisabled();
});

test("dialog_traps_focus_closes_on_escape_and_returns_focus", async () => {
  mocks.knownRepos.mockResolvedValue(["/work/a"]);
  render(<App />);
  const opener = await screen.findByRole("button", { name: "New session" });
  opener.focus();
  const dialog = await openDialog();
  const repo = within(dialog).getByRole("combobox", { name: "Repository" });
  expect(repo).toHaveFocus();

  const start = within(dialog).getByRole("button", { name: "Start" });
  start.focus();
  fireEvent.keyDown(start, { key: "Tab" });
  expect(repo).toHaveFocus();
  fireEvent.keyDown(repo, { key: "Tab", shiftKey: true });
  expect(start).toHaveFocus();

  fireEvent.keyDown(document.body, { key: "Escape" });
  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  expect(opener).toHaveFocus();
});

test("alertdialog_focuses_cancel_and_closes_on_escape", async () => {
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "ready")]);
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "Close alpha" }));
  const confirm = await screen.findByRole("alertdialog", { name: "Close session?" });
  expect(within(confirm).getByRole("button", { name: "Cancel" })).toHaveFocus();
  fireEvent.keyDown(document.body, { key: "Escape" });
  await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
  expect(mocks.agentClose).not.toHaveBeenCalled();
});

test("tabs_use_roving_focus_arrows_and_linked_panels", async () => {
  mocks.agentList.mockResolvedValue([
    live("k1", "/work/alpha", "ready"),
    live("k2", "/work/beta", "ready"),
  ]);
  render(<App />);
  const pane = await screen.findByRole("region", { name: "Pane 1" });
  const list = await within(pane).findByRole("tablist");
  const tabs = await within(list).findAllByRole("tab");
  expect(tabs.length).toBeGreaterThanOrEqual(3);
  const selected = tabs.filter((t) => t.getAttribute("aria-selected") === "true");
  expect(selected).toHaveLength(1);
  for (const t of tabs) {
    expect(t.tabIndex).toBe(t === selected[0] ? 0 : -1);
    const panel = document.getElementById(t.getAttribute("aria-controls") ?? "");
    expect(panel?.getAttribute("role")).toBe("tabpanel");
    expect(panel?.getAttribute("aria-labelledby")).toBe(t.id);
  }

  fireEvent.keyDown(selected[0], { key: "ArrowRight" });
  const next = tabs[(tabs.indexOf(selected[0]) + 1) % tabs.length];
  await waitFor(() => expect(next).toHaveAttribute("aria-selected", "true"));
  expect(next).toHaveFocus();
  fireEvent.keyDown(next, { key: "End" });
  await waitFor(() => expect(tabs[tabs.length - 1]).toHaveAttribute("aria-selected", "true"));
  fireEvent.keyDown(tabs[tabs.length - 1], { key: "Home" });
  await waitFor(() => expect(tabs[0]).toHaveAttribute("aria-selected", "true"));
});

test("events_before_start_resolves_are_not_lost", async () => {
  mocks.knownRepos.mockResolvedValue(["/work/early"]);
  mocks.agentStart.mockImplementation(async () => {
    act(() => {
      listeners.agentEvent?.({
        sessionKey: "key-new",
        event: {
          kind: "ready",
          agentSessionId: "a1",
          model: "m",
          permissionMode: "plan",
          cwd: "/work/early",
          mcpServers: [],
          slashCommands: [],
        } as never,
      });
    });
    return "key-new";
  });
  render(<App />);
  const dialog = await openDialog();
  await within(dialog).findByRole("option", { name: "/work/early" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Start" }));
  expect(await screen.findByLabelText("early — Ready")).toBeInTheDocument();
  const mode = await screen.findByRole("combobox", { name: "Permission mode", hidden: false });
  expect((mode as HTMLSelectElement).value).toBe("plan");
});

test("agent_list_failure_is_shown", async () => {
  mocks.agentList.mockRejectedValue(new Error("host down"));
  render(<App />);
  expect(await screen.findByRole("alert")).toHaveTextContent("host down");
});
