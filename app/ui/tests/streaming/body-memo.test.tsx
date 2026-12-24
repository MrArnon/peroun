import { act, cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import { ChatView } from "../../src/chat/ChatView";
import { listeners, resetApi } from "../workspace/helpers";

const parsed = vi.hoisted(() => [] as string[]);

vi.mock("../../src/MarkdownText", () => ({
  MarkdownText: ({ text }: { text: string }) => {
    parsed.push(text);
    return <span>{text}</span>;
  },
}));
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

beforeEach(() => {
  resetApi();
  parsed.length = 0;
});

afterEach(cleanup);

const push = (event: AgentEvent) =>
  act(() => {
    listeners.agentEvent?.({ sessionKey: "k-memo", event });
  });

test("thinking_deltas_do_not_re_parse_the_reply", () => {
  render(<ChatView sessionKey="k-memo" title="Chat" cwd="/tmp/project" />);
  push({ kind: "textDelta", messageId: "m1", text: "Answer", index: 1 });
  const before = parsed.filter((t) => t === "Answer").length;
  expect(before).toBeGreaterThan(0);
  for (const bit of ["one", " two", " three"]) {
    push({ kind: "textDelta", messageId: "m1", text: bit, index: 0, thinking: true });
  }
  expect(document.body.textContent).toContain("Answer");
  expect(parsed.filter((t) => t === "Answer").length).toBe(before);
});
