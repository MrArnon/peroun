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

function push(event: AgentEvent) {
  act(() => {
    listener?.({ sessionKey: "k1", event });
  });
}

function mount() {
  render(<ChatView sessionKey="k1" title="My chat" profileName="Work" cwd="/tmp/project" />);
  push({
    kind: "ready",
    agentSessionId: "s1",
    model: "m",
    permissionMode: "default",
    cwd: "/tmp/project",
    mcpServers: [],
    slashCommands: [],
  });
}

beforeEach(() => {
  listener = null;
  vi.mocked(api.agentPrompt).mockReset().mockResolvedValue(undefined);
  vi.mocked(api.agentInterrupt).mockReset().mockResolvedValue(undefined);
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

test("mode_pill_menu_sets_mode", () => {
  mount();
  const pill = screen.getByRole("button", { name: "Mode: Manual" });
  fireEvent.click(pill);

  const menu = screen.getByRole("menu");
  const names = (["menuitem", "menuitemradio", "menuitemcheckbox"] as const)
    .flatMap((role) => within(menu).queryAllByRole(role))
    .map((i) => i.textContent);
  expect(names).toEqual(expect.arrayContaining(["Manual", "Accept edits", "Plan"]));

  fireEvent.click(within(menu).getByRole("menuitemradio", { name: "Plan" }));
  expect(api.agentSetMode).toHaveBeenCalledWith("k1", "plan");
  expect(screen.queryByRole("menu")).not.toBeInTheDocument();
});

test("send_becomes_stop_while_running", () => {
  mount();
  expect(screen.getByRole("button", { name: "Send" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Interrupt" })).not.toBeInTheDocument();

  const box = screen.getByRole("textbox", { name: "Message" });
  fireEvent.change(box, { target: { value: "work please" } });
  fireEvent.keyDown(box, { key: "Enter" });

  expect(screen.queryByRole("button", { name: "Send" })).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Interrupt" }));
  expect(api.agentInterrupt).toHaveBeenCalledWith("k1");

  push({ kind: "turnEnd", isError: false, durationMs: 5 });
  expect(screen.getByRole("button", { name: "Send" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Interrupt" })).not.toBeInTheDocument();
});

test("input_grows_with_content", () => {
  mount();
  const box = screen.getByRole("textbox", { name: "Message" });
  const rows = () => Number(box.getAttribute("rows"));

  expect(rows()).toBe(1);

  fireEvent.change(box, { target: { value: "a\nb\nc" } });
  expect(rows()).toBe(3);

  fireEvent.change(box, { target: { value: Array.from({ length: 200 }, () => "x").join("\n") } });
  expect(rows()).toBeGreaterThan(3);
  expect(rows()).toBeLessThan(200);

  fireEvent.change(box, { target: { value: "" } });
  expect(rows()).toBe(1);
});
