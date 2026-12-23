import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import * as api from "../../src/api";
import { ChatView } from "../../src/chat/ChatView";

vi.mock("../../src/api", () => ({
  agentStart: vi.fn(),
  agentPrompt: vi.fn(),
  agentInterrupt: vi.fn(),
  agentSetMode: vi.fn(),
  agentRespond: vi.fn(),
  agentClose: vi.fn(),
  agentList: vi.fn(),
  onAgentEvent: vi.fn(),
}));

type Listener = (p: { sessionKey: string; event: AgentEvent }) => void;

let listener: Listener | null = null;

function push(event: unknown) {
  act(() => {
    listener?.({ sessionKey: "k1", event: event as AgentEvent });
  });
}

const ready = (permissionMode: string) => ({
  kind: "ready",
  agentSessionId: "s1",
  model: "m",
  permissionMode,
  cwd: "/tmp/project",
  mcpServers: [],
  slashCommands: [],
});

function mount(mode = "default") {
  render(<ChatView sessionKey="k1" title="My chat" profileName="Work" cwd="/tmp/project" />);
  push(ready(mode));
}

const pill = () => screen.getByRole("button", { name: /^Mode: / });

const menuNames = (menu: HTMLElement) =>
  (["menuitem", "menuitemradio", "menuitemcheckbox"] as const)
    .flatMap((role) => within(menu).queryAllByRole(role))
    .map((i) => i.textContent?.trim());

const describedBy = (el: HTMLElement) =>
  (el.getAttribute("aria-describedby") ?? "")
    .split(/\s+/)
    .filter(Boolean)
    .map((id) => document.getElementById(id)?.textContent ?? "")
    .join(" ");

beforeEach(() => {
  listener = null;
  vi.mocked(api.agentSetMode).mockReset().mockResolvedValue(undefined);
  vi.mocked(api.onAgentEvent)
    .mockReset()
    .mockImplementation((cb: Listener) => {
      listener = cb;
      return () => {
        listener = null;
      };
    });
});

afterEach(cleanup);

test("menu_lists_real_modes_without_bypass", () => {
  mount();
  fireEvent.click(pill());
  const menu = screen.getByRole("menu");

  const radios = within(menu)
    .getAllByRole("menuitemradio")
    .map((i) => i.textContent?.trim());
  expect(radios).toEqual(["Auto", "Plan", "Accept edits", "Manual"]);
  expect(within(menu).queryByText("Don't ask")).not.toBeInTheDocument();

  fireEvent.click(within(menu).getByRole("menuitem", { name: "More" }));
  expect(within(menu).getByRole("menuitemradio", { name: "Don't ask" })).toBeInTheDocument();

  expect(menuNames(menu).join(" ")).not.toMatch(/bypass/i);
  expect(document.body.textContent).not.toMatch(/bypass/i);
});

test("choosing_a_mode_calls_set_mode_and_closes_the_menu", () => {
  mount();
  fireEvent.click(pill());
  fireEvent.click(screen.getByRole("menuitemradio", { name: "Accept edits" }));
  expect(api.agentSetMode).toHaveBeenCalledWith("k1", "acceptEdits");
  expect(screen.queryByRole("menu")).not.toBeInTheDocument();

  fireEvent.click(pill());
  fireEvent.click(screen.getByRole("menuitem", { name: "More" }));
  fireEvent.click(screen.getByRole("menuitemradio", { name: "Don't ask" }));
  expect(api.agentSetMode).toHaveBeenLastCalledWith("k1", "dontAsk");
  expect(api.agentSetMode).toHaveBeenCalledTimes(2);
  expect(screen.queryByRole("menu")).not.toBeInTheDocument();
});

test("pill_shows_reported_mode", () => {
  mount("acceptEdits");
  expect(screen.getByRole("button", { name: "Mode: Accept edits" })).toBeInTheDocument();

  push({ kind: "modeChanged", mode: "plan" });
  expect(screen.getByRole("button", { name: "Mode: Plan" })).toBeInTheDocument();

  push({ kind: "modeChanged", mode: "auto" });
  expect(screen.getByRole("button", { name: "Mode: Auto" })).toBeInTheDocument();

  push({ kind: "modeChanged", mode: "default" });
  expect(screen.getByRole("button", { name: "Mode: Manual" })).toBeInTheDocument();

  push({ kind: "modeChanged", mode: "dontAsk" });
  expect(screen.getByRole("button", { name: "Mode: Don't ask" })).toBeInTheDocument();
  expect(screen.getAllByRole("button", { name: /^Mode: / })).toHaveLength(1);
});

test("auto_unavailable_falls_back_and_explains", () => {
  mount("default");
  push({
    kind: "modeUnavailable",
    requested: "auto",
    actual: "default",
    reason: "Auto mode needs a supported model",
  });

  const el = pill();
  expect(el).toHaveAccessibleName(/^Mode: Manual/);
  const explained = `${el.getAttribute("title") ?? ""} ${describedBy(el)}`;
  expect(explained).toContain("Auto mode needs a supported model");
});
