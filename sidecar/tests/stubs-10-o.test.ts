import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";
import { createMapState, mapMessage } from "../src/claude/map.js";
import { accessEvent, planLimitEvents } from "../src/claude/planLimits.js";
import type { AgentEvent } from "../src/protocol.js";

type Dict = Record<string, unknown>;

const LIMITS = fileURLToPath(new URL("../../fixtures/release-1-1/limits/", import.meta.url));
const fixture = (name: string): Dict => JSON.parse(readFileSync(`${LIMITS}${name}`, "utf8"));
const map = (m: unknown): AgentEvent[] => mapMessage(m as never, createMapState());

test("plan_limit_events_answer_as_today", () => {
  const sessions = fixture("events.json").sessions as { turns: { event: Dict | null }[] }[];
  const frames = sessions.flatMap((s) => s.turns.map((t) => t.event)).filter((e): e is Dict => !!e);
  expect(frames.length).toBeGreaterThan(0);
  for (const frame of frames) {
    expect(planLimitEvents(frame)).toEqual([{ kind: "other", type: "rate_limit_event" }]);
    expect(map(frame)).toEqual([{ kind: "other", type: "rate_limit_event" }]);
  }
  for (const name of ["waitingOnLimit", "waitingOnLimitUnnamed"]) {
    const frame = (fixture("retry.json")[name] as { frame: Dict }).frame;
    expect(planLimitEvents(frame), name).toEqual([{ kind: "other", type: "system/api_retry" }]);
    expect(map(frame), name).toEqual([{ kind: "other", type: "system/api_retry" }]);
  }
});

test("access_event_answers_null", () => {
  const cases = Object.values(fixture("account-info.json"))
    .filter((v): v is { accountInfo: Dict } => typeof v === "object" && v !== null)
    .map((v) => v.accountInfo);
  expect(cases.length).toBeGreaterThan(5);
  for (const info of [...cases, null, "fake", 7]) {
    for (const kind of [null, "key", "gateway", "bedrock", "vertex", "account"]) {
      expect(accessEvent(info, kind), JSON.stringify([info, kind])).toBeNull();
    }
  }
});
