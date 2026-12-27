import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import type { PlanEntry } from "../../src/agent-types";
import AgentPlan from "../../src/agents/AgentPlan";
import { modeLabel } from "../../src/chat/modes";
import { initialChatState, reduce } from "../../src/chat/reducer";
import { ToolCard } from "../../src/chat/ToolCard";
import { effortName } from "../../src/chat/values";

afterEach(cleanup);

const PROTO_KEYS = ["toString", "constructor", "hasOwnProperty", "__proto__", "valueOf"];

test("plan_entry_with_unknown_status_shows_as_to_do", () => {
  const entries = PROTO_KEYS.map((status) => ({
    content: `Fake ${status} step`,
    priority: "low",
    status,
  })) as unknown as PlanEntry[];
  entries.push({ content: "Fake missing", priority: "low" } as unknown as PlanEntry);
  render(<AgentPlan entries={entries} />);
  const items = within(screen.getByRole("list")).getAllByRole("listitem");
  expect(items).toHaveLength(PROTO_KEYS.length + 1);
  for (const li of items) expect(li.textContent).toContain("To do");
});

const toolIcon = (name: string) => {
  render(<ToolCard item={{ kind: "tool", toolUseId: "fake-id", name, input: {}, result: null }} />);
  const html = screen.getByRole("button", { expanded: false }).querySelectorAll("svg")[1].innerHTML;
  cleanup();
  return html;
};

test("tool_named_like_a_prototype_key_gets_the_plain_icon", () => {
  const plain = toolIcon("FakeUnknownTool");
  expect(plain).not.toBe("");
  for (const name of PROTO_KEYS) expect(toolIcon(name)).toBe(plain);
});

test("mode_and_effort_names_ignore_prototype_keys", () => {
  for (const key of PROTO_KEYS) {
    expect(modeLabel(key)).toBe(key);
    expect(typeof effortName(key)).toBe("string");
    expect(effortName(key).toLowerCase()).toBe(key.toLowerCase());
  }
});

test("tool_id_like_a_prototype_key_gets_no_result_from_nowhere", () => {
  for (const id of ["toString", "constructor", "valueOf"]) {
    const state = reduce(initialChatState(), {
      kind: "assistantMessage",
      messageId: "fake-m",
      blocks: [{ type: "toolUse", id, name: "Fake", input: {} }],
    });
    const tool = state.items.find((i) => i.kind === "tool");
    expect(tool).toMatchObject({ kind: "tool", toolUseId: id, result: null });
  }
});
