import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { installMatchMedia, tauri } from "../theme/harness";
import { type LiveSession, live, mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const LAYOUT_KEY = "peroun.workspace.layout";

const chat = (key: string, name: string): LiveSession => ({
  ...live(key, `/repo/${name}`, "ready"),
  agentSessionId: `id-${name}`,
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

const seed = (panes: { tabs: string[]; active: string | null }[], focus = 0) =>
  localStorage.setItem(LAYOUT_KEY, JSON.stringify({ panes, focus }));

const savedFocus = () => JSON.parse(localStorage.getItem(LAYOUT_KEY) ?? "null")?.focus;

const press = (init: KeyboardEventInit) =>
  act(() => {
    fireEvent.keyDown(document.body, init);
  });

const ctrlTab = { key: "Tab", code: "Tab", ctrlKey: true };
const ctrlShiftTab = { key: "Tab", code: "Tab", ctrlKey: true, shiftKey: true };
const ctrlL = { key: "l", code: "KeyL", ctrlKey: true };
const ctrlBackquote = { key: "`", code: "Backquote", ctrlKey: true };

const panelOf = (tab: HTMLElement) => {
  const panel = document.getElementById(tab.getAttribute("aria-controls") ?? "");
  if (!panel) throw new Error("tab has no panel");
  return panel;
};

const messageBoxOf = (tab: HTMLElement) =>
  within(panelOf(tab)).getByRole("textbox", { name: "Message" });

const blur = () => (document.activeElement as HTMLElement | null)?.blur();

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
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("next_and_previous_session_wrap", async () => {
  seed([
    { tabs: ["chat:ka", "chat:kb"], active: "chat:ka" },
    { tabs: ["chat:kc"], active: "chat:kc" },
  ]);
  mocks.agentList.mockResolvedValue([chat("ka", "alpha"), chat("kb", "beta"), chat("kc", "gamma")]);
  render(<App />);
  const pane1 = await screen.findByRole("region", { name: "Pane 1" });
  const pane2 = await screen.findByRole("region", { name: "Pane 2" });
  await within(pane2).findByRole("tab", { name: /gamma/ });
  const tab = (pane: HTMLElement, name: RegExp) => within(pane).getByRole("tab", { name });
  expect(tab(pane1, /alpha/)).toHaveAttribute("aria-selected", "true");

  await press(ctrlTab);
  await waitFor(() => expect(tab(pane1, /beta/)).toHaveAttribute("aria-selected", "true"));

  await press(ctrlTab);
  await waitFor(() => expect(savedFocus()).toBe(1));
  expect(tab(pane2, /gamma/)).toHaveAttribute("aria-selected", "true");

  await press(ctrlTab);
  await waitFor(() => expect(tab(pane1, /alpha/)).toHaveAttribute("aria-selected", "true"));
  await waitFor(() => expect(savedFocus()).toBe(0));

  await press(ctrlShiftTab);
  await waitFor(() => expect(savedFocus()).toBe(1));
  expect(tab(pane2, /gamma/)).toHaveAttribute("aria-selected", "true");
  expect(tab(pane1, /alpha/)).toHaveAttribute("aria-selected", "true");
  expect(tab(pane1, /beta/)).toHaveAttribute("aria-selected", "false");
});

test("focus_message_box", async () => {
  seed([{ tabs: ["chat:ka", "chat:kb"], active: "chat:ka" }]);
  mocks.agentList.mockResolvedValue([chat("ka", "alpha"), chat("kb", "beta")]);
  mocks.listSessions.mockResolvedValue([row("past-1", "Past work")]);
  render(<App />);
  const alpha = await screen.findByRole("tab", { name: /alpha/ });
  const beta = await screen.findByRole("tab", { name: /beta/ });
  await waitFor(() => expect(messageBoxOf(alpha)).toBeInTheDocument());

  blur();
  await press(ctrlL);
  await waitFor(() => expect(messageBoxOf(alpha)).toHaveFocus());

  fireEvent.click(beta);
  await waitFor(() => expect(beta).toHaveAttribute("aria-selected", "true"));
  fireEvent.click(await screen.findByRole("option", { name: /Past work/ }));
  const transcript = await screen.findByRole("tab", { name: /Past work/ });
  await waitFor(() => expect(transcript).toHaveAttribute("aria-selected", "true"));

  blur();
  await press(ctrlL);
  await waitFor(() => expect(beta).toHaveAttribute("aria-selected", "true"));
  await waitFor(() => expect(messageBoxOf(beta)).toHaveFocus());
});

test("new_terminal_uses_the_chat_folder", async () => {
  seed([{ tabs: ["chat:ka"], active: "chat:ka" }]);
  mocks.agentList.mockResolvedValue([chat("ka", "alpha")]);
  render(<App />);
  await screen.findByRole("tab", { name: /alpha/ });
  await press(ctrlBackquote);
  await waitFor(() =>
    expect(mocks.ptyOpenShell).toHaveBeenCalledWith("/repo/alpha", expect.anything()),
  );
  cleanup();

  localStorage.clear();
  mocks.ptyOpenShell.mockClear();
  seed([{ tabs: [], active: null }]);
  mocks.agentList.mockResolvedValue([]);
  render(<App />);
  await screen.findByRole("region", { name: "Pane 1" });
  await waitFor(() => expect(mocks.agentList).toHaveBeenCalled());
  await press(ctrlBackquote);
  await waitFor(() => expect(mocks.ptyOpenShell).toHaveBeenCalledWith(null, expect.anything()));
  expect(mocks.ptyOpenShell).toHaveBeenCalledTimes(1);
});

test("terminal_keeps_its_keys", async () => {
  seed([{ tabs: ["chat:ka"], active: "chat:ka" }]);
  mocks.agentList.mockResolvedValue([chat("ka", "alpha")]);
  mocks.ptyList.mockResolvedValue([{ id: "pty-1", sessionId: "s-1", exited: null }]);
  render(<App />);
  const alpha = await screen.findByRole("tab", { name: /alpha/ });
  const terminal = await screen.findByRole("tab", { name: /Terminal/ });
  fireEvent.click(alpha);
  await waitFor(() => expect(alpha).toHaveAttribute("aria-selected", "true"));
  fireEvent.click(terminal);
  await waitFor(() => expect(terminal).toHaveAttribute("aria-selected", "true"));

  // Stands in for xterm, which cancels and stops the Ctrl keys it turns into shell input.
  const panel = panelOf(terminal);
  const consume = (e: Event) => {
    e.preventDefault();
    e.stopPropagation();
  };
  panel.addEventListener("keydown", consume);
  act(() => {
    fireEvent.keyDown(panel, ctrlL);
  });
  await act(async () => {
    await new Promise((r) => setTimeout(r, 50));
  });
  expect(terminal).toHaveAttribute("aria-selected", "true");
  expect(alpha).toHaveAttribute("aria-selected", "false");
  for (const box of screen.queryAllByRole("textbox", { name: "Message", hidden: true })) {
    expect(box).not.toHaveFocus();
  }
  panel.removeEventListener("keydown", consume);

  await press(ctrlL);
  await waitFor(() => expect(alpha).toHaveAttribute("aria-selected", "true"));
});
