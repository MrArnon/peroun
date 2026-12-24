import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ChatView } from "../../src/chat/ChatView";
import { createChatStore } from "../../src/chat/sessionStore";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

beforeEach(() => {
  resetApi();
});

afterEach(cleanup);

const mount = (store: ReturnType<typeof createChatStore>, key = "k1") =>
  render(<ChatView sessionKey={key} title="Chat" cwd="/tmp/project" store={store} />);

const box = () => screen.getByRole("textbox", { name: "Message" }) as HTMLTextAreaElement;

test("a_remounted_chat_keeps_its_unsent_draft", () => {
  const store = createChatStore();
  const first = mount(store);
  fireEvent.change(box(), { target: { value: "half a thought" } });
  first.unmount();

  mount(store);
  expect(box().value).toBe("half a thought");
  cleanup();

  mount(store, "k2");
  expect(box().value).toBe("");
});

test("sending_clears_the_kept_draft", async () => {
  const store = createChatStore();
  mount(store);
  fireEvent.change(box(), { target: { value: "send me" } });
  await act(async () => {
    fireEvent.keyDown(box(), { key: "Enter" });
  });
  expect(mocks.agentPrompt).toHaveBeenCalledWith("k1", "send me");
  expect(store.draft("k1")).toBe("");
  cleanup();
  mount(store);
  expect(box().value).toBe("");
});

test("a_restarted_session_carries_the_draft", () => {
  const store = createChatStore();
  store.setDraft("old", "not sent yet");
  store.carry("old", "new", "Session restarted");
  expect(store.draft("new")).toBe("not sent yet");
  expect(store.draft("old")).toBe("");
});

test("a_closed_session_drops_its_draft", () => {
  const store = createChatStore();
  store.setDraft("k1", "never sent");
  store.dispatch("k1", { kind: "closed", reason: "closed by user" });
  expect(store.draft("k1")).toBe("");
});
