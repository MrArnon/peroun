import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterAll, expect, test, vi } from "vitest";
import { createAcpBackend } from "../src/acp/backend.js";
import { createMapper, createPipe, eventBytes, splitText } from "../src/acp/map.js";
import { decodeConfigOptions } from "../src/acp/options.js";
import {
  MAX_EVENT_BYTES,
  MAX_MODE_ID_CHARS,
  MAX_OPTION_VALUE_CHARS,
  TEXT,
} from "../src/acp/types.js";
import type { AgentSession } from "../src/backend.js";
import type { AgentEvent } from "../src/protocol.js";

vi.setConfig({ testTimeout: 60_000 });

const mapped = (updates: unknown[]): AgentEvent[] => {
  const out: AgentEvent[] = [];
  const pipe = createPipe((e) => out.push(e));
  const mapper = createMapper(pipe.push);
  mapper.startPeriod(true);
  for (const u of updates) mapper.update(u);
  mapper.endPeriod();
  pipe.flush();
  return out;
};

test("agent_text_and_tool_results_lose_control_characters", () => {
  const dirty = "fake \u001b[32mgreen\u0007 line\r\nnext\tcol";
  const events = mapped([
    { sessionUpdate: "agent_message_chunk", content: { type: "text", text: dirty } },
    {
      sessionUpdate: "tool_call",
      toolCallId: "fake-run",
      title: "fake",
      kind: "execute",
      status: "completed",
      content: [{ type: "content", content: { type: "text", text: dirty } }],
    },
  ]);
  const clean = "fake [32mgreen line\nnext\tcol";
  const message = events.find(
    (e) => e.kind === "assistantMessage" && e.messageId.startsWith("acp-1"),
  );
  expect(message).toMatchObject({ blocks: [{ type: "text", text: clean }] });
  expect(events.find((e) => e.kind === "toolResult")).toMatchObject({ text: clean });
});

test("current_ids_past_their_limit_are_left_out_not_cut", () => {
  const long = "m".repeat(MAX_MODE_ID_CHARS + 1);
  const events = mapped([{ sessionUpdate: "current_mode_update", currentModeId: long }]);
  expect(events.filter((e) => e.kind === "modeChanged")).toEqual([]);
  const [option] =
    decodeConfigOptions([
      {
        id: "fake-model",
        name: "Fake",
        type: "select",
        currentValue: "v".repeat(MAX_OPTION_VALUE_CHARS + 1),
        options: [{ value: "fake-a", name: "A" }],
      },
    ]) ?? [];
  expect(option).toMatchObject({ type: "select", current: "" });
});

test("a_diff_that_grows_when_escaped_never_makes_a_tool_card_too_large", () => {
  const events = mapped([
    {
      sessionUpdate: "tool_call",
      toolCallId: "fake-edit",
      title: "fake edit",
      kind: "edit",
      content: [
        {
          type: "diff",
          path: "/tmp/alpha/fake.txt",
          oldText: "\u0001".repeat(300_000),
          newText: "\u0001".repeat(1_300_000),
        },
      ],
    },
    { sessionUpdate: "tool_call_update", toolCallId: "fake-edit", status: "completed" },
  ]);
  expect(events.filter((e) => eventBytes(e) > MAX_EVENT_BYTES)).toEqual([]);
  expect(events.some((e) => e.kind === "notice" && e.text === TEXT.eventTooLarge)).toBe(false);
  const card = events.find((e) => e.kind === "assistantMessage") as Extract<
    AgentEvent,
    { kind: "assistantMessage" }
  >;
  expect(card.blocks[0]).toMatchObject({ type: "toolUse", id: "fake-edit" });
  expect(JSON.stringify(card)).toContain("diff too large to show");
  expect(events.at(-1)).toMatchObject({ kind: "toolResult", toolUseId: "fake-edit" });
});

test("a_card_whose_other_fields_grow_when_escaped_still_fits_one_event", () => {
  const lone = "\ud800";
  const path = `/${lone.repeat(4_095)}`;
  const events = mapped([
    {
      sessionUpdate: "tool_call",
      toolCallId: "fake-room",
      title: lone.repeat(500),
      kind: "execute",
      locations: [{ path }],
      rawInput: "\u{1F600}".repeat(65_534),
      content: [{ type: "diff", path, oldText: "\u0001".repeat(1_354_000), newText: "" }],
    },
    { sessionUpdate: "tool_call_update", toolCallId: "fake-room", status: "completed" },
  ]);
  expect(events.filter((e) => eventBytes(e) > MAX_EVENT_BYTES)).toEqual([]);
  expect(events.some((e) => e.kind === "notice" && e.text === TEXT.eventTooLarge)).toBe(false);
  const card = events.find((e) => e.kind === "assistantMessage") as Extract<
    AgentEvent,
    { kind: "assistantMessage" }
  >;
  expect(card.blocks[0]).toMatchObject({ type: "toolUse", id: "fake-room" });
  expect(JSON.stringify(card)).toContain("diff too large to show");
  expect(events.at(-1)).toMatchObject({ kind: "toolResult", toolUseId: "fake-room" });
});

test("text_that_grows_when_escaped_splits_in_a_few_steps", () => {
  const text = '"'.repeat(4 * 1_048_576);
  let made = 0;
  const pieces = splitText(text, (piece) => {
    made++;
    return { kind: "userMessage", text: piece };
  });
  expect(pieces.join("")).toBe(text);
  for (const p of pieces)
    expect(eventBytes({ kind: "userMessage", text: p })).toBeLessThanOrEqual(MAX_EVENT_BYTES);
  expect(made).toBeLessThan(12);
});

const FAKE = fileURLToPath(new URL("../../fixtures/acp/fake-agent.mjs", import.meta.url));
const dir = mkdtempSync(join(tmpdir(), "peroun-acp-minors-"));
const sessions: AgentSession[] = [];
afterAll(async () => {
  await Promise.all(sessions.map((s) => s.close({ quitting: true }).catch(() => {})));
  rmSync(dir, { recursive: true, force: true });
});

test("a_prompt_past_the_write_cap_is_refused_and_the_session_lives", async () => {
  const file = join(dir, "scenario.json");
  writeFileSync(file, JSON.stringify({}));
  const events: AgentEvent[] = [];
  const params = {
    sessionKey: "fake-key",
    cwd: dir,
    agent: { program: process.execPath, args: [FAKE, file], name: "fake-agent" },
  };
  const session = await createAcpBackend().start(params as never, (e) => events.push(e));
  sessions.push(session);
  await vi.waitFor(() => expect(events.some((e) => e.kind === "ready")).toBe(true));
  await session.prompt("\u4e00".repeat(6_000_000));
  expect(events.filter((e) => e.kind === "promptBlocked")).toEqual([
    { kind: "promptBlocked", reason: TEXT.promptTooLarge },
  ]);
  await session.prompt("fake small prompt");
  await vi.waitFor(() => expect(events.some((e) => e.kind === "turnEnd")).toBe(true), {
    timeout: 10_000,
  });
  expect(events.filter((e) => e.kind === "error" || e.kind === "closed")).toEqual([]);
});
