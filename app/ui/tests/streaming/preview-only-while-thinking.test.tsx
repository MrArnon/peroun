import { act, cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import { ChatView } from "../../src/chat/ChatView";
import { thinkingPreview } from "../../src/chat/preview";
import { listeners, resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

beforeEach(() => {
  resetApi();
});

afterEach(cleanup);

const push = (event: AgentEvent) =>
  act(() => {
    listeners.agentEvent?.({ sessionKey: "k-live", event });
  });

test("the_preview_leaves_once_text_streams", () => {
  render(<ChatView sessionKey="k-live" title="Chat" cwd="/tmp/project" />);
  push({ kind: "textDelta", messageId: "m1", text: "Weighing", index: 0, thinking: true });
  expect(document.querySelector(".thinking-preview")).not.toBeNull();
  push({ kind: "textDelta", messageId: "m1", text: "Answer", index: 1 });
  expect(document.querySelector(".thinking-preview")).toBeNull();
  expect(document.querySelector(".thinking-live")).toBeNull();
});

test("a_long_thought_previews_as_its_whole_text_would", () => {
  const word = (i: number) => `w${i}${i % 7 === 0 ? "\n\n" : " "}`;
  const long = Array.from({ length: 400 }, (_, i) => word(i)).join("");
  const whole = long.replace(/\s+/g, " ").trim();
  expect(thinkingPreview(long)).toBe(`…${whole.slice(-120)}`);
});
