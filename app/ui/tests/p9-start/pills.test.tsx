import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ChatView } from "../../src/chat/ChatView";
import { rememberModels } from "../../src/chat/modelCache";
import { createChatStore } from "../../src/chat/sessionStore";
import { AGENT_START_NOTE_MS } from "../../src/releaseLimits";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

type Rows = Parameters<typeof rememberModels>[1];

const WAITS = "Applies when the agent is ready";

const kept = [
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

const explained = (el: HTMLElement) =>
  [
    el.getAttribute("title") ?? "",
    ...(el.getAttribute("aria-describedby") ?? "")
      .split(/\s+/)
      .filter(Boolean)
      .map((id) => document.getElementById(id)?.textContent ?? ""),
  ].join(" ");

const politeSays = (text: string) =>
  Array.from(document.querySelectorAll<HTMLElement>('[aria-live="polite"], [role="status"]'))
    .filter((el) => el.getAttribute("aria-live") !== "off")
    .some((el) => (el.textContent ?? "").includes(text));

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
  vi.useRealTimers();
  localStorage.clear();
});

test("pills_show_before_the_agent_answers", () => {
  const bare = mount();
  const empty = screen.getByRole("button", { name: /^Model/ });
  expect(empty.textContent?.trim()).toBe("Model");
  fireEvent.click(empty);
  const menu = screen.getByRole("menu");
  expect(within(menu).getByText("The agent has not listed its models yet")).toBeInTheDocument();
  expect(within(menu).queryAllByRole("menuitemradio")).toEqual([]);
  for (const item of within(menu).queryAllByRole("menuitem")) {
    expect(item).toHaveAttribute("aria-disabled", "true");
  }
  bare.unmount();

  rememberModels("default:inherit", kept);
  store = createChatStore();
  mount();
  const mode = screen.getByRole("button", { name: /^Mode: Default/ });
  expect(mode).toBeEnabled();
  const model = screen.getByRole("button", { name: /^Model/ });
  expect(model).toBeEnabled();
  expect(explained(model)).toContain("Model (last known list)");
  expect(screen.getByRole("button", { name: /^Effort/ })).toBeEnabled();

  fireEvent.click(model);
  expect(screen.getAllByRole("menuitemradio").map((i) => i.textContent?.trim())).toEqual([
    "Fake One",
    "Fake Two",
  ]);
  fireEvent.click(screen.getByRole("menuitemradio", { name: "Fake Two" }));
  expect(mocks.agentSetModel).toHaveBeenCalledWith("k1", "m2");

  fireEvent.click(screen.getByRole("button", { name: /^Mode: Default/ }));
  fireEvent.click(screen.getByRole("menuitemradio", { name: "Plan" }));
  expect(mocks.agentSetMode).toHaveBeenCalledWith("k1", "plan");
  expect(mocks.agentPrompt).not.toHaveBeenCalled();
});

test("a_pick_before_the_answer_says_it_waits", () => {
  rememberModels("default:inherit", kept);
  mount();
  send({ kind: "optionsQueued", mode: "plan", model: "m2" });

  const mode = screen.getByRole("button", { name: /^Mode: Plan/ });
  expect(explained(mode)).toContain(WAITS);
  expect(politeSays("Mode: Plan, applies when the agent is ready")).toBe(true);
  const model = screen.getByRole("button", { name: /^Model: Fake Two/ });
  expect(explained(model)).toContain(WAITS);

  send({ kind: "modeChanged", mode: "plan" });
  expect(explained(screen.getByRole("button", { name: /^Mode: Plan/ }))).not.toContain(WAITS);
  expect(politeSays("Mode: Plan, applies when the agent is ready")).toBe(false);
  expect(explained(screen.getByRole("button", { name: /^Model: Fake Two/ }))).toContain(WAITS);

  send({ kind: "models", models: kept, current: "m2", effort: null });
  expect(explained(screen.getByRole("button", { name: /^Model: Fake Two/ }))).not.toContain(WAITS);
});

test("starting_note_after_one_second", () => {
  vi.useFakeTimers();
  const note = "Starting the agent…";
  const shown = () => (document.body.textContent ?? "").includes(note);
  const first = mount();
  act(() => {
    vi.advanceTimersByTime(AGENT_START_NOTE_MS - 1);
  });
  expect(shown()).toBe(false);
  act(() => {
    vi.advanceTimersByTime(1);
  });
  expect(shown()).toBe(true);
  send({ kind: "models", models: kept, current: "m1", effort: null });
  expect(shown()).toBe(false);
  first.unmount();

  store = createChatStore();
  mount();
  act(() => {
    vi.advanceTimersByTime(AGENT_START_NOTE_MS);
  });
  expect(shown()).toBe(true);
  send({
    kind: "ready",
    agentSessionId: "fake-session",
    model: "m1",
    permissionMode: "default",
    cwd: "/tmp/project",
    mcpServers: [],
    slashCommands: [],
  });
  expect(shown()).toBe(false);
});

test("a_failed_pending_mode_holds_back_the_message", () => {
  mount();
  send({ kind: "optionsQueued", mode: "plan" });
  send({ kind: "userPrompt", text: "first held", uuid: "uuid-fake-0001" });
  send({ kind: "userPrompt", text: "second held", uuid: "uuid-fake-0002" });
  const outsideBox = { ignore: "script, style, textarea" };
  expect(screen.getAllByText("first held", outsideBox).length).toBeGreaterThan(0);
  expect(screen.getAllByText("second held", outsideBox).length).toBeGreaterThan(0);

  fireEvent.change(box(), { target: { value: "draft typed since" } });
  const notice = "Could not set the mode: fake refusal; your message was not sent";
  send({ kind: "notice", text: notice });
  send({
    kind: "promptsReturned",
    prompts: [
      { uuid: "uuid-fake-0001", text: "first held" },
      { uuid: "uuid-fake-0002", text: "second held" },
    ],
  });

  expect(screen.queryAllByText("first held", outsideBox)).toEqual([]);
  expect(screen.queryAllByText("second held", outsideBox)).toEqual([]);
  expect(box().value).toBe("first held\n\nsecond held\n\ndraft typed since");
  expect(screen.getByText(notice)).toBeInTheDocument();
});
