import { cleanup } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { resetApi } from "../workspace/helpers";
import {
  agentKey,
  box,
  DAY,
  type Loaded,
  listed,
  load,
  NOW,
  type Ref,
  ref,
  seed,
  stored,
  type,
  wait,
} from "./helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

let t: Loaded;

const many = (n: number): Ref[] =>
  Array.from({ length: n }, (_, i) => ref(`fake-many-${String(i).padStart(3, "0")}`));
const NEW = ref("fake-newest");
const OLD = ref("fake-week-old");
const RECENT = ref("fake-six-days");

async function start(refs: Ref[]) {
  vi.resetModules();
  await import("../../src/api");
  resetApi();
  listed(refs);
  t = await load();
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] });
  vi.setSystemTime(NOW);
}

beforeEach(() => {
  localStorage.clear();
  sessionStorage.clear();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
  localStorage.clear();
  sessionStorage.clear();
});

test("two_hundred_newest_are_kept", async () => {
  const older = many(200);
  const entries: Record<string, { text: string; at: number }> = {};
  older.forEach((r, i) => {
    entries[agentKey(r)] = { text: `fake draft ${i}`, at: NOW.getTime() - (i + 1) * 60_000 };
  });
  seed(entries);
  await start([...older, NEW]);

  t.mount("s-fake-new", agentKey(NEW));
  type("the newest fake draft");
  wait(500);

  const kept = stored();
  expect(Object.keys(kept)).toHaveLength(200);
  expect(kept[agentKey(NEW)]?.text).toBe("the newest fake draft");
  expect(kept[agentKey(older[199] as Ref)]).toBeUndefined();
  for (const r of older.slice(0, 199)) expect(kept[agentKey(r)], r.id).toBeDefined();
});

test("week_old_drafts_are_dropped", async () => {
  seed({
    [agentKey(OLD)]: { text: "eight days old", at: NOW.getTime() - 8 * DAY },
    [agentKey(RECENT)]: { text: "six days old", at: NOW.getTime() - 6 * DAY },
  });
  await start([OLD, RECENT]);
  expect(t.drafts.hasDraft(agentKey(OLD))).toBe(false);
  expect(t.drafts.hasDraft(agentKey(RECENT))).toBe(true);

  t.mount("s-fake-old", agentKey(OLD));
  expect(box().value).toBe("");
  cleanup();

  t.mount("s-fake-recent", agentKey(RECENT));
  expect(box().value).toBe("six days old");
  type("six days old, and today");
  wait(500);
  const kept = stored();
  expect(kept[agentKey(OLD)]).toBeUndefined();
  expect(kept[agentKey(RECENT)]?.text).toBe("six days old, and today");
});
