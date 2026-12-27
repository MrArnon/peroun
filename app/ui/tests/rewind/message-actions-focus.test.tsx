import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ChatView } from "../../src/chat/ChatView";
import { createChatStore } from "../../src/chat/sessionStore";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

type Store = ReturnType<typeof createChatStore>;
type StoreEvent = Parameters<Store["dispatch"]>[1];

let store: Store;
let seq = 0;
const send = (event: StoreEvent) => {
  seq += 1;
  act(() => {
    store.dispatch("s-focus", event, seq);
  });
};

beforeEach(() => {
  resetApi();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  store = createChatStore();
  seq = 0;
});

afterEach(cleanup);

test.each([
  ["Rewind files to here", "agentRewindFiles"],
  ["Fork from here", "agentFork"],
])("focus_comes_back_after_%s", async (label, call) => {
  let answer: (value: unknown) => void = () => {};
  mocks[call] = vi.fn(
    () =>
      new Promise((resolve) => {
        answer = resolve;
      }),
  );
  render(<ChatView sessionKey="s-focus" title="Chat" cwd="/fake/work" store={store} />);
  send({ kind: "userPrompt", text: "fake message", uuid: "uuid-fake-focus" } as StoreEvent);
  send({ kind: "turnEnd", isError: false, durationMs: 1 } as StoreEvent);

  const button = await screen.findByRole("button", { name: "Message actions" });
  button.focus();
  fireEvent.keyDown(button, { key: "ArrowDown" });
  await act(async () => {
    fireEvent.click(within(screen.getByRole("menu")).getByRole("menuitem", { name: label }));
  });
  expect(mocks[call]).toHaveBeenCalled();
  // A disabled button loses focus in the webview; the page falls back to the body.
  const elsewhere = document.body.appendChild(document.createElement("input"));
  elsewhere.focus();
  elsewhere.remove();
  expect(document.activeElement).toBe(document.body);

  await act(async () => {
    answer({ outcome: "cancelled" });
  });
  await act(async () => {});
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "Message actions" }));
});
