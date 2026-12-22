import { expect, test } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import { type ChatState, initialChatState, reduce } from "../../src/chat/reducer";

test("hooks item caps entries and counts the rest", () => {
  const hook: AgentEvent = { kind: "hook", event: "E", name: "n", outcome: "success" };
  let state: ChatState = initialChatState();
  for (let i = 0; i < 53; i++) state = reduce(state, hook);
  const [item] = state.items;
  expect(item?.kind === "hooks" && [item.entries.length, item.more]).toEqual([50, 3]);
});
