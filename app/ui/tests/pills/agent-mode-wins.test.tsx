import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ChatView } from "../../src/chat/ChatView";
import { createChatStore } from "../../src/chat/sessionStore";
import { resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

let store: ReturnType<typeof createChatStore>;

const send = (event: Record<string, unknown>) =>
  act(() => {
    store.dispatch("k1", event as never);
  });

const ready = (permissionMode: string) => ({
  kind: "ready",
  agentSessionId: "s1",
  model: "big",
  permissionMode,
  cwd: "/tmp/project",
  mcpServers: [],
  slashCommands: [],
});

beforeEach(() => {
  resetApi();
  store = createChatStore();
  render(<ChatView sessionKey="k1" title="My chat" cwd="/tmp/project" store={store} />);
});

afterEach(cleanup);

test("agent_mode_replaces_the_requested_mode", () => {
  send({ kind: "modeRequested", mode: "auto" });
  expect(screen.getByRole("button", { name: "Mode: Auto" })).toBeInTheDocument();

  send(ready("plan"));
  expect(screen.getByRole("button", { name: "Mode: Plan" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Mode: Auto" })).toBeNull();
});

test("agent_mode_replaces_the_settings_mode", () => {
  send({ kind: "modeRequested", mode: null });
  send({ kind: "settingsMode", mode: "plan" });
  expect(
    screen.getByRole("button", { name: "Mode: Plan (from your settings)" }),
  ).toBeInTheDocument();

  send(ready("acceptEdits"));
  expect(screen.getByRole("button", { name: /^Mode: Accept edits/ })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /^Mode: Plan/ })).toBeNull();
});

test("agent_mode_wins_when_the_request_comes_after_it", () => {
  send(ready("plan"));
  send({ kind: "modeRequested", mode: "auto" });
  expect(screen.getByRole("button", { name: "Mode: Plan" })).toBeInTheDocument();
});
