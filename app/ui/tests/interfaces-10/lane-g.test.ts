import { expect, test } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import { noteAuth, seenState } from "../../src/agents/authSeen";

test("auth_seen_stub_keeps_nothing", () => {
  expect(seenState("fake-agent")).toBe("notChecked");
  const events = [
    { kind: "authRequired", methods: [] },
    {
      kind: "ready",
      agentSessionId: "fake-s-1",
      model: "m",
      permissionMode: "default",
      cwd: "/fake",
    },
    { kind: "closed", reason: "fake" },
  ] as unknown as AgentEvent[];
  for (const event of events) {
    noteAuth("fake-agent", event);
    expect(seenState("fake-agent"), event.kind).toBe("notChecked");
  }
  expect(seenState("fake-other-agent")).toBe("notChecked");
});
