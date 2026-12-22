import { expect, test } from "vitest";
import { createMapState, mapMessage } from "../src/claude/map.js";

const run = (output: string) =>
  mapMessage(
    {
      type: "system",
      subtype: "hook_response",
      hook_name: "n",
      hook_event: "SessionStart",
      output,
      stdout: output,
      stderr: "",
      outcome: "success",
    } as never,
    createMapState(),
  )[0] as Record<string, unknown>;

test("system message is bounded to 4000 characters", () => {
  const event = run(JSON.stringify({ systemMessage: "m".repeat(9000) }));
  expect((event.message as string).length).toBe(4000);
});

test("context is bounded to 16000 characters", () => {
  const event = run(
    JSON.stringify({ hookSpecificOutput: { additionalContext: "c".repeat(50000) } }),
  );
  expect((event.context as string).length).toBe(16000);
});
