import { act, render } from "@testing-library/react";
import { vi } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import * as api from "../../src/api";
import { ChatView } from "../../src/chat/ChatView";

type Listener = (p: { sessionKey: string; event: AgentEvent }) => void;

let listener: Listener | null = null;

export function push(event: AgentEvent) {
  act(() => {
    listener?.({ sessionKey: "k1", event });
  });
}

export function setup(resolve: (cwd: string, path: string) => string | null) {
  listener = null;
  const mocked = api as unknown as Record<string, ReturnType<typeof vi.fn>>;
  for (const name of [
    "agentPrompt",
    "agentInterrupt",
    "agentSetMode",
    "agentRespond",
    "agentClose",
    "openPath",
    "revealPath",
  ]) {
    mocked[name]?.mockReset().mockResolvedValue(undefined);
  }
  mocked.resolvePath
    ?.mockReset()
    .mockImplementation((cwd: string, path: string) => Promise.resolve(resolve(cwd, path)));
  vi.mocked(api.onAgentEvent)
    .mockReset()
    .mockImplementation((cb: Listener) => {
      listener = cb;
      return () => {
        listener = null;
      };
    });
  render(<ChatView sessionKey="k1" title="t" cwd="/tmp/project" />);
  push({
    kind: "ready",
    agentSessionId: "s1",
    model: "m",
    permissionMode: "default",
    cwd: "/tmp/project",
    mcpServers: [],
    slashCommands: [],
  });
}

export const assistantText = (text: string): AgentEvent => ({
  kind: "assistantMessage",
  messageId: "m1",
  blocks: [{ type: "text", text }],
});

export const assistantTool = (name: string, input: unknown): AgentEvent => ({
  kind: "assistantMessage",
  messageId: "m2",
  blocks: [{ type: "toolUse", id: "t1", name, input }],
});
