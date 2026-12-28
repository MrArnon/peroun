import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ChatView } from "../../src/chat/ChatView";
import { createChatStore } from "../../src/chat/sessionStore";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

let store: ReturnType<typeof createChatStore>;

const send = (event: Record<string, unknown>) =>
  act(() => {
    store.dispatch("k1", event as never);
  });

const mount = () =>
  render(<ChatView sessionKey="k1" title="My chat" cwd="/tmp/project" store={store} />);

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
  for (const name of ["agentSetModel", "agentSetEffort"]) {
    mocks[name] = vi.fn().mockResolvedValue(undefined);
  }
  store = createChatStore();
});

afterEach(cleanup);

test("requested_mode_shows_at_once", () => {
  mount();
  send({ kind: "modeRequested", mode: "auto" });

  const pill = screen.getByRole("button", { name: "Mode: Auto" });
  expect(pill).toBeEnabled();
  fireEvent.click(pill);
  fireEvent.click(screen.getByRole("menuitemradio", { name: "Plan" }));
  expect(mocks.agentSetMode).toHaveBeenCalledWith("k1", "plan");
  expect(mocks.agentPrompt).not.toHaveBeenCalled();
});

test("settings_mode_shows_from_settings", () => {
  mount();
  send({ kind: "modeRequested", mode: null });
  expect(screen.getByRole("button", { name: "Mode: Default" })).toBeEnabled();

  send({ kind: "settingsMode", mode: "plan" });
  expect(screen.getByRole("button", { name: "Mode: Plan (from your settings)" })).toBeEnabled();
});

test("settings_mode_after_ready_is_ignored", () => {
  mount();
  send(ready("default"));
  send({ kind: "settingsMode", mode: "plan" });

  expect(screen.getByRole("button", { name: /^Mode: Manual/ })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /^Mode: Plan/ })).toBeNull();
  expect(screen.getAllByRole("button", { name: /^Mode: / })).toHaveLength(1);
});

test("pills_show_at_open_and_change_before_the_first_prompt", () => {
  mount();
  send({
    kind: "models",
    models: [
      { value: "big", displayName: "Big", description: "", effortLevels: ["low", "high"] },
      { value: "small", displayName: "Small", description: "", effortLevels: [] },
    ],
    current: "big",
    effort: "high",
  });

  const model = screen.getByRole("button", { name: "Model: Big" });
  const effort = screen.getByRole("button", { name: "Effort: High" });
  expect(model).toBeEnabled();
  expect(effort).toBeEnabled();
  expect(mocks.agentPrompt).not.toHaveBeenCalled();

  fireEvent.click(effort);
  fireEvent.click(screen.getByRole("menuitemradio", { name: "Low" }));
  expect(mocks.agentSetEffort).toHaveBeenCalledWith("k1", "low");

  fireEvent.click(screen.getByRole("button", { name: "Model: Big" }));
  fireEvent.click(screen.getByRole("menuitemradio", { name: "Small" }));
  expect(mocks.agentSetModel).toHaveBeenCalledWith("k1", "small");
  expect(mocks.agentPrompt).not.toHaveBeenCalled();
});
