import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ChatView } from "../../src/chat/ChatView";
import { rememberModels } from "../../src/chat/modelCache";
import { createChatStore } from "../../src/chat/sessionStore";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

type Rows = Parameters<typeof rememberModels>[1];

const rows = [
  { value: "m1", displayName: "Fake One", description: "", effortLevels: ["low", "high"] },
  { value: "m2", displayName: "Fake Two", description: "", effortLevels: ["low", "high"] },
] as unknown as Rows;

let store: ReturnType<typeof createChatStore>;

const send = (event: Record<string, unknown>) =>
  act(() => {
    store.dispatch("k1", event as never);
  });

const mount = () =>
  render(<ChatView sessionKey="k1" title="Fake chat" cwd="/tmp/project" store={store} />);

const box = () => screen.getByRole("textbox", { name: "Message" }) as HTMLTextAreaElement;

beforeEach(() => {
  localStorage.clear();
  resetApi();
  for (const name of ["agentSetMode", "agentSetModel", "agentSetEffort", "agentPrompt"]) {
    mocks[name] = vi.fn().mockResolvedValue(undefined);
  }
  store = createChatStore();
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

test("pill_tooltips_carry_the_full_value", () => {
  mount();
  send({ kind: "models", models: rows, current: "m2", effort: "high" });
  expect(screen.getByRole("button", { name: /^Model: Fake Two/ })).toHaveAttribute(
    "title",
    "Model: Fake Two",
  );
  expect(screen.getByRole("button", { name: /^Effort: High/ })).toHaveAttribute(
    "title",
    "Effort: High",
  );
});

test("a_waiting_pick_keeps_its_value_and_the_wait_in_the_tooltip", () => {
  rememberModels("default:inherit", rows);
  mount();
  send({ kind: "optionsQueued", model: "m2" });
  const title = screen.getByRole("button", { name: /^Model: Fake Two/ }).getAttribute("title");
  expect(title).toMatch(/^Model.*: Fake Two/);
  expect(title).toContain("Applies when the agent is ready");
});

test("a_failed_pending_mode_puts_the_pill_back", () => {
  mount();
  send({ kind: "modeRequested", mode: null });
  send({ kind: "settingsMode", mode: "acceptEdits" });
  send({ kind: "optionsQueued", mode: "plan" });
  expect(screen.getByRole("button", { name: /^Mode: Plan/ })).toBeInTheDocument();

  send({ kind: "notice", text: "Could not set the mode: fake refusal" });
  send({ kind: "optionsQueued" });
  const pill = screen.getByRole("button", { name: /^Mode: / });
  expect(pill.getAttribute("aria-label")).not.toMatch(/Plan/);
  expect(pill.getAttribute("title") ?? "").not.toContain("Applies when the agent is ready");

  send({ kind: "ready", permissionMode: "acceptEdits", slashCommands: [] });
  fireEvent.change(box(), { target: { value: "fake next message" } });
  fireEvent.keyDown(box(), { key: "Enter" });
  expect(mocks.agentPrompt).toHaveBeenCalled();
  expect(screen.getByRole("button", { name: /^Mode: / }).getAttribute("aria-label")).not.toMatch(
    /Plan/,
  );
});

test("the_more_row_is_a_listbox_group_not_bare_content", () => {
  mount();
  const commands = Array.from({ length: 52 }, (_, i) => ({
    name: `fake-${String(i + 1).padStart(2, "0")}`,
    description: "Fake.",
    argumentHint: "",
  }));
  send({ kind: "commands", commands });
  fireEvent.change(box(), { target: { value: "/" } });
  const list = screen.getByRole("listbox", { name: "Slash commands" });
  for (const child of Array.from(list.children)) {
    expect(["option", "group"]).toContain(child.getAttribute("role"));
  }
  expect(screen.getByText("and 2 more").closest('[role="group"]')).not.toBeNull();
});
