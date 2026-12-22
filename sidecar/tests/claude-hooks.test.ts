import { expect, test } from "vitest";
import { createMapState, mapMessage } from "../src/claude/map.js";
import type { AgentEvent } from "../src/protocol.js";

const map = (m: unknown, state = createMapState()): AgentEvent[] => mapMessage(m as never, state);

const response = (over: Record<string, unknown>) => ({
  type: "system",
  subtype: "hook_response",
  hook_id: "h1",
  hook_name: "SessionStart:startup",
  hook_event: "SessionStart",
  output: "",
  stdout: "",
  stderr: "",
  outcome: "success",
  uuid: "u",
  session_id: "s",
  ...over,
});

const only = (events: AgentEvent[]): Record<string, unknown> => {
  expect(events).toHaveLength(1);
  const [event] = events;
  expect(event?.kind).toBe("hook");
  return event as unknown as Record<string, unknown>;
};

test("session_start_context_maps_to_hook_context", () => {
  const output = JSON.stringify({
    hookSpecificOutput: {
      hookEventName: "SessionStart",
      additionalContext: "Use the probe skill.",
    },
  });
  const event = only(map(response({ output, stdout: output })));
  expect(event).toEqual({
    kind: "hook",
    event: "SessionStart",
    name: "SessionStart:startup",
    outcome: "success",
    context: "Use the probe skill.",
  });
  expect(event).not.toHaveProperty("message");
  expect(event).not.toHaveProperty("output");
  expect(event).not.toHaveProperty("exitCode");
});

test("system_message_maps_to_message", () => {
  const output = JSON.stringify({ systemMessage: "Probe ready." });
  const event = only(map(response({ output, stdout: output, exit_code: 0 })));
  expect(event).toMatchObject({
    kind: "hook",
    event: "SessionStart",
    name: "SessionStart:startup",
    outcome: "success",
    message: "Probe ready.",
  });
  expect(event).not.toHaveProperty("context");
  expect(event).not.toHaveProperty("output");
});

test("plain_output_maps_to_output_truncated", () => {
  const short = only(map(response({ output: "  hello probe \n", stdout: "  hello probe \n" })));
  expect(short.output).toBe("hello probe");
  expect(short).not.toHaveProperty("context");
  expect(short).not.toHaveProperty("message");

  const long = "x".repeat(5000);
  const truncated = only(map(response({ output: long, stdout: long })));
  expect(typeof truncated.output).toBe("string");
  expect((truncated.output as string).length).toBeLessThanOrEqual(4000);
  expect((truncated.output as string).length).toBeGreaterThan(0);
});

test("failed_hook_uses_stderr", () => {
  const failed = only(
    map(
      response({
        output: "stdout text",
        stdout: "stdout text",
        stderr: "  boom: probe failed\n",
        exit_code: 2,
        outcome: "error",
      }),
    ),
  );
  expect(failed).toMatchObject({
    kind: "hook",
    outcome: "error",
    output: "boom: probe failed",
    exitCode: 2,
  });

  const long = "e".repeat(6000);
  const cancelled = only(map(response({ stderr: long, outcome: "cancelled" })));
  expect(cancelled.outcome).toBe("cancelled");
  expect((cancelled.output as string).length).toBeLessThanOrEqual(4000);

  const fallback = only(
    map(response({ output: "only stdout", stdout: "only stdout", stderr: "", outcome: "error" })),
  );
  expect(fallback.output).toBe("only stdout");
});

test("hook_started_maps_to_other", () => {
  const events = map({
    type: "system",
    subtype: "hook_started",
    hook_id: "h1",
    hook_name: "SessionStart:startup",
    hook_event: "SessionStart",
    uuid: "u",
    session_id: "s",
  });
  expect(events).toHaveLength(1);
  expect(events[0]?.kind).toBe("other");
});
