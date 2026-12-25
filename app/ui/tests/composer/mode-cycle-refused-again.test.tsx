import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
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
const send = (event: Record<string, unknown>) => {
  seq += 1;
  act(() => {
    store.dispatch("s-refused", event as StoreEvent, seq);
  });
};

const refused = {
  kind: "modeUnavailable",
  requested: "plan",
  actual: "auto",
  reason: "Plan is not available for this session",
};

beforeEach(() => {
  resetApi();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.agentSetMode = vi.fn().mockResolvedValue(undefined);
  store = createChatStore();
  seq = 0;
});

afterEach(cleanup);

test("a_refusal_with_the_same_reason_still_ends_the_wait", () => {
  render(<ChatView sessionKey="s-refused" title="Chat" cwd="/fake/work" store={store} />);
  send({
    kind: "ready",
    agentSessionId: "agent-fake",
    model: "m",
    permissionMode: "auto",
    cwd: "/fake/work",
    mcpServers: [],
    slashCommands: [],
  });
  const box = screen.getByRole("textbox", { name: "Message" });
  const shiftTab = () => fireEvent.keyDown(box, { key: "Tab", code: "Tab", shiftKey: true });

  shiftTab();
  send(refused);
  shiftTab();
  send(refused);
  shiftTab();

  expect(mocks.agentSetMode.mock.calls.map((c) => c[1])).toEqual(["plan", "plan", "plan"]);
});
