import { expect, test } from "vitest";
import { createMapState, mapMessage } from "../src/claude/map.js";
import type { AgentEvent } from "../src/protocol.js";

test("the_current_model_without_a_window_borrows_none", () => {
  const state = createMapState();
  mapMessage(
    {
      type: "system",
      subtype: "init",
      session_id: "s",
      model: "m-a",
      cwd: "/tmp/work",
      permissionMode: "default",
      mcp_servers: [],
      slash_commands: [],
    },
    state,
  );
  mapMessage(
    {
      type: "assistant",
      parent_tool_use_id: null,
      message: { id: "m1", content: [], usage: { input_tokens: 10 } },
    },
    state,
  );
  const events: AgentEvent[] = mapMessage(
    {
      type: "result",
      subtype: "success",
      is_error: false,
      num_turns: 1,
      duration_ms: 1,
      modelUsage: {
        "m-a": { inputTokens: 10 },
        "m-sub": { inputTokens: 90000, contextWindow: 100000 },
      },
    },
    state,
  );
  expect(events.filter((e) => e.kind === "contextUsage")).toEqual([]);
});
