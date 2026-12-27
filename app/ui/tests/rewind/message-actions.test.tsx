import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ChatView } from "../../src/chat/ChatView";
import { createChatStore } from "../../src/chat/sessionStore";
import { live, mocks, resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

type Store = ReturnType<typeof createChatStore>;
type StoreEvent = Parameters<Store["dispatch"]>[1];

const UUID = "uuid-fake-0001";
const REWIND = "Rewind files to here";
const FORK = "Fork from here";
const FORK_REWIND = "Fork and rewind files";

let store: Store;
let seq = 0;
const onForked = vi.fn();

function send(event: StoreEvent) {
  seq += 1;
  act(() => {
    store.dispatch("s-1", event, seq);
  });
}

function mount() {
  render(
    <ChatView sessionKey="s-1" title="Chat" cwd="/fake/work" store={store} onForked={onForked} />,
  );
}

async function idleMessage(text = "the message text", uuid: string | undefined = UUID) {
  send({ kind: "userPrompt", text, ...(uuid ? { uuid } : {}) } as StoreEvent);
  send({ kind: "turnEnd", isError: false, durationMs: 1 } as StoreEvent);
  await screen.findAllByRole("button", { name: "Message actions" });
}

const actionsButton = () => screen.getByRole("button", { name: "Message actions" });

function openMenu() {
  fireEvent.click(actionsButton());
  return screen.getByRole("menu");
}

async function choose(name: string) {
  const menu = openMenu();
  await act(async () => {
    fireEvent.click(within(menu).getByRole("menuitem", { name }));
  });
}

const flush = () => act(async () => {});

const notices = () => store.get("s-1").items.filter((item) => item.kind === "notice");

beforeEach(() => {
  resetApi();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.agentRewindFiles = vi.fn().mockResolvedValue({ outcome: "cancelled" });
  mocks.agentFork = vi.fn().mockResolvedValue({ outcome: "cancelled" });
  onForked.mockReset();
  store = createChatStore();
  seq = 0;
});

afterEach(cleanup);

test("actions_only_on_messages_with_ids", async () => {
  mount();
  await idleMessage("with an id", UUID);
  await idleMessage("without an id", undefined);
  send({
    kind: "assistantMessage",
    messageId: "m-fake-1",
    blocks: [{ type: "text", text: "a reply" }],
  } as StoreEvent);

  expect(screen.getByText("with an id")).toBeInTheDocument();
  expect(screen.getByText("without an id")).toBeInTheDocument();
  expect(screen.getByText("a reply")).toBeInTheDocument();
  expect(screen.getAllByRole("button", { name: "Message actions" })).toHaveLength(1);

  await choose(REWIND);
  expect(mocks.agentRewindFiles).toHaveBeenCalledWith("s-1", UUID);
});

test("menu_keys", async () => {
  mount();
  await idleMessage();
  const button = actionsButton();
  const menu = openMenu();
  const items = within(menu).getAllByRole("menuitem");
  expect(items.map((item) => item.textContent?.trim())).toEqual([REWIND, FORK, FORK_REWIND]);
  const [rewind, fork, both] = items;
  expect(document.activeElement).toBe(rewind);

  fireEvent.keyDown(document.activeElement ?? menu, { key: "ArrowDown" });
  expect(document.activeElement).toBe(fork);
  fireEvent.keyDown(document.activeElement ?? menu, { key: "ArrowDown" });
  expect(document.activeElement).toBe(both);
  fireEvent.keyDown(document.activeElement ?? menu, { key: "Home" });
  expect(document.activeElement).toBe(rewind);
  fireEvent.keyDown(document.activeElement ?? menu, { key: "End" });
  expect(document.activeElement).toBe(both);

  fireEvent.keyDown(document.activeElement ?? menu, { key: "Escape" });
  expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  expect(document.activeElement).toBe(button);
  expect(mocks.agentRewindFiles).not.toHaveBeenCalled();
  expect(mocks.agentFork).not.toHaveBeenCalled();
});

test("rewind_calls_the_core", async () => {
  mocks.agentRewindFiles.mockResolvedValue({
    outcome: "unavailable",
    reason: "No files changed since this message",
  });
  mount();
  await idleMessage();
  await choose(REWIND);
  await flush();
  expect(mocks.agentRewindFiles).toHaveBeenCalledTimes(1);
  expect(mocks.agentRewindFiles).toHaveBeenCalledWith("s-1", UUID);
  expect(await screen.findByText("No files changed since this message")).toBeInTheDocument();
});

test("cancel_adds_nothing", async () => {
  mount();
  await idleMessage();
  const before = store.get("s-1").items.length;
  await choose(REWIND);
  await flush();
  expect(mocks.agentRewindFiles).toHaveBeenCalledWith("s-1", UUID);
  expect(store.get("s-1").items).toHaveLength(before);
  expect(notices()).toHaveLength(0);
});

test("fork_hands_over_the_session_and_text", async () => {
  const session = live("s-2", "/fake/work", "ready");
  mocks.agentFork.mockResolvedValueOnce({ outcome: "forked", session, rewound: null });
  mount();
  await idleMessage("the message text");

  await choose(FORK);
  await flush();
  expect(mocks.agentFork).toHaveBeenCalledWith("s-1", UUID, false);
  expect(onForked).toHaveBeenCalledTimes(1);
  expect(onForked).toHaveBeenCalledWith(session, "the message text");

  await choose(FORK_REWIND);
  await flush();
  expect(mocks.agentFork).toHaveBeenLastCalledWith("s-1", UUID, true);
  expect(mocks.agentFork).toHaveBeenCalledTimes(2);
  expect(onForked).toHaveBeenCalledTimes(1);
  expect(mocks.agentRewindFiles).not.toHaveBeenCalled();
});

function expectAllDisabled(description: string) {
  const menu = openMenu();
  const items = within(menu).getAllByRole("menuitem");
  expect(items).toHaveLength(3);
  for (const item of items) {
    expect(item).toHaveAttribute("aria-disabled", "true");
    expect(item).toHaveAccessibleDescription(description);
  }
  for (const item of items) {
    fireEvent.click(item);
  }
  const still = within(screen.getByRole("menu")).getByRole("menuitem", { name: FORK });
  still.focus();
  fireEvent.keyDown(still, { key: "Enter" });
  fireEvent.keyDown(still, { key: " " });
  expect(document.activeElement).toBe(still);
}

test("running_and_closed_disable", async () => {
  mount();
  send({ kind: "userPrompt", text: "the message text", uuid: UUID } as StoreEvent);
  expect(store.get("s-1").running).toBe(true);
  await screen.findByRole("button", { name: "Message actions" });

  expectAllDisabled("Stop the agent first");
  await flush();
  expect(mocks.agentRewindFiles).not.toHaveBeenCalled();
  expect(mocks.agentFork).not.toHaveBeenCalled();

  fireEvent.keyDown(document.activeElement ?? document.body, { key: "Escape" });
  send({ kind: "closed", reason: "fake reason" } as StoreEvent);
  expect(store.get("s-1").closed).toBe(true);

  expectAllDisabled("Restart the session first");
  await flush();
  expect(mocks.agentRewindFiles).not.toHaveBeenCalled();
  expect(mocks.agentFork).not.toHaveBeenCalled();
  expect(onForked).not.toHaveBeenCalled();
});

test("busy_while_in_flight", async () => {
  let answer: (value: unknown) => void = () => {};
  mocks.agentFork.mockReturnValue(
    new Promise((resolve) => {
      answer = resolve;
    }),
  );
  mount();
  await idleMessage();
  await choose(FORK);
  expect(mocks.agentFork).toHaveBeenCalledWith("s-1", UUID, false);
  const button = actionsButton();
  expect(button).toBeDisabled();
  expect(button).toHaveAttribute("aria-busy", "true");

  await act(async () => {
    answer({ outcome: "cancelled" });
  });
  await flush();
  expect(actionsButton()).toBeEnabled();
  expect(actionsButton()).not.toHaveAttribute("aria-busy", "true");
  expect(onForked).not.toHaveBeenCalled();
});

test("failure_becomes_a_notice", async () => {
  mocks.agentRewindFiles.mockRejectedValue(new Error("boom"));
  mount();
  await idleMessage();
  await choose(REWIND);
  await flush();
  expect(mocks.agentRewindFiles).toHaveBeenCalledWith("s-1", UUID);
  expect(await screen.findByText("Request failed: boom")).toBeInTheDocument();
});
