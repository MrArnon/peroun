// @ts-expect-error the UI's types leave out Node.js
import { existsSync, readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { createElement } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentEvent, PlanLimit } from "../../src/agent-types";
import {
  forgetPlan,
  notePlan,
  onPlanSeen,
  type PlanState,
  planSeen,
} from "../../src/chat/planSeen";

const state = vi.hoisted(() => ({ loads: 0, props: [] as unknown[] }));

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/chat/planLimits/PlanLimits", async () => {
  state.loads++;
  const { createElement: h } = await import("react");
  const Fake = (props: Record<string, unknown>) => {
    state.props.push(props);
    return h("span", { role: "note", "aria-label": "fake plan limits" });
  };
  return { default: Fake, PlanLimits: Fake };
});

vi.setConfig({ testTimeout: 20_000 });

const src: string = fileURLToPath(new URL("../../src/", import.meta.url));
const budgets: string = fileURLToPath(new URL("../../lazy-chunks.d/", import.meta.url));
const read = (rel: string): string => readFileSync(`${src}${rel}`, "utf8");

type Same<A, B> = [A] extends [B] ? ([B] extends [A] ? true : false) : false;
type Access = Extract<AgentEvent, { kind: "planAccess" }>;
type Limits = Extract<AgentEvent, { kind: "planLimits" }>;

const limit = (over: Partial<PlanLimit> = {}): PlanLimit => ({
  window: "fiveHour",
  label: null,
  usedPercent: 38,
  status: "allowed",
  resetsAt: 1800010800,
  seenAt: 1_700_000_000_000,
  ...over,
});
const limits = (...list: PlanLimit[]): AgentEvent => ({ kind: "planLimits", limits: list });
const key = (l: PlanLimit) => `${l.window}|${l.label ?? ""}`;
const byWindow = (s: PlanState) => [...s.limits].sort((a, b) => key(a).localeCompare(key(b)));

const KEYS = ["fake-k1", "fake-k2"];

beforeEach(() => {
  for (const k of KEYS) forgetPlan(k);
});

afterEach(() => {
  cleanup();
});

test("plan_events_are_typed", () => {
  const checks: true[] = [
    true satisfies Same<keyof Access, "kind" | "access" | "plan">,
    true satisfies Same<Access["access"], "plan" | "usage" | "unknown">,
    true satisfies Same<Access["plan"], string | null>,
    true satisfies Same<keyof Limits, "kind" | "limits">,
    true satisfies Same<Limits["limits"], PlanLimit[]>,
    true satisfies Same<
      keyof PlanLimit,
      "window" | "label" | "usedPercent" | "status" | "resetsAt" | "seenAt"
    >,
    true satisfies Same<
      PlanLimit["window"],
      "fiveHour" | "sevenDay" | "sevenDayModel" | "overage" | "other"
    >,
    true satisfies Same<PlanLimit["label"], string | null>,
    true satisfies Same<PlanLimit["usedPercent"], number | null>,
    true satisfies Same<PlanLimit["status"], "allowed" | "warning" | "reached" | null>,
    true satisfies Same<PlanLimit["resetsAt"], number | null>,
    true satisfies Same<PlanLimit["seenAt"], number>,
    true satisfies Same<PlanState["access"], "plan" | "usage" | "unknown" | null>,
    true satisfies Same<PlanState["plan"], string | null>,
    true satisfies Same<PlanState["limits"], PlanLimit[]>,
  ];
  expect(checks.every(Boolean)).toBe(true);

  const decoded = JSON.parse(
    JSON.stringify([
      { kind: "planAccess", access: "usage", plan: null },
      limits(limit({ window: "sevenDayModel", label: "fake-model", usedPercent: null })),
    ]),
  ) as AgentEvent[];
  const seen = decoded.map((e) =>
    e.kind === "planAccess" ? e.access : e.kind === "planLimits" ? e.limits[0]?.label : null,
  );
  expect(seen).toEqual(["usage", "fake-model"]);
  // @ts-expect-error an access the spec does not name
  const bad: AgentEvent = { kind: "planAccess", access: "free", plan: null };
  expect(bad.kind).toBe("planAccess");
});

test("plan_seen_keeps_the_latest_per_session", () => {
  expect(planSeen("fake-k1")).toEqual({ access: null, plan: null, limits: [] });

  notePlan("fake-k1", { kind: "planAccess", access: "unknown", plan: null });
  notePlan("fake-k1", { kind: "planAccess", access: "plan", plan: "Fake Plan" });
  expect(planSeen("fake-k1")).toMatchObject({ access: "plan", plan: "Fake Plan" });

  const fiveA = limit({ usedPercent: 38, seenAt: 1 });
  const week = limit({ window: "sevenDay", usedPercent: 12, resetsAt: 1800345600, seenAt: 1 });
  notePlan("fake-k1", limits(fiveA, week));
  const fiveB = limit({ usedPercent: 41, seenAt: 2 });
  notePlan("fake-k1", limits(fiveB));
  expect(byWindow(planSeen("fake-k1")), "each window keeps its latest value").toEqual(
    byWindow({ access: "plan", plan: "Fake Plan", limits: [fiveB, week] }),
  );

  const included = limit({ window: "overage", label: "seven_day_overage_included", seenAt: 3 });
  const extra = limit({ window: "overage", label: null, usedPercent: null, seenAt: 3 });
  notePlan("fake-k1", limits(included, extra));
  notePlan(
    "fake-k1",
    limits(limit({ window: "overage", label: null, status: "warning", seenAt: 4 })),
  );
  const overage = planSeen("fake-k1").limits.filter((l) => l.window === "overage");
  expect(overage.map(key).sort(), "replaced by window and label").toEqual([
    "overage|",
    "overage|seven_day_overage_included",
  ]);
  expect(overage.find((l) => l.label === null)?.status).toBe("warning");

  notePlan("fake-k1", { kind: "other", type: "rate_limit_event" });
  expect(planSeen("fake-k1").limits).toHaveLength(4);

  expect(planSeen("fake-k2"), "sessions are kept apart").toEqual({
    access: null,
    plan: null,
    limits: [],
  });
  notePlan("fake-k2", { kind: "planAccess", access: "usage", plan: null });
  expect(planSeen("fake-k1").access).toBe("plan");
  expect(planSeen("fake-k2")).toEqual({ access: "usage", plan: null, limits: [] });
});

test("plan_seen_keeps_the_latest_per_session: capped at 16 windows", () => {
  for (let i = 0; i < 20; i++) {
    notePlan("fake-k1", limits(limit({ window: "other", label: `fake_window_${i}`, seenAt: i })));
  }
  const kept = planSeen("fake-k1").limits;
  expect(kept).toHaveLength(16);
  expect(
    kept.map((l) => l.label),
    "the latest window is kept",
  ).toContain("fake_window_19");

  notePlan("fake-k1", limits(limit({ window: "other", label: "fake_window_19", usedPercent: 99 })));
  const again = planSeen("fake-k1").limits;
  expect(again).toHaveLength(16);
  expect(again.find((l) => l.label === "fake_window_19")?.usedPercent).toBe(99);

  notePlan("fake-k2", limits(...Array.from({ length: 20 }, (_, i) => limit({ label: `w${i}` }))));
  expect(planSeen("fake-k2").limits.length).toBeLessThanOrEqual(16);
});

test("plan_seen_keeps_the_latest_per_session: listeners and forgetting", () => {
  const one = vi.fn();
  const two = vi.fn();
  const stopOne = onPlanSeen("fake-k1", one);
  onPlanSeen("fake-k2", two);

  notePlan("fake-k1", limits(limit()));
  expect(one).toHaveBeenCalled();
  expect(two, "another session's listener is not told").not.toHaveBeenCalled();

  one.mockClear();
  stopOne();
  notePlan("fake-k1", { kind: "planAccess", access: "plan", plan: null });
  expect(one, "an unsubscribed listener is not told").not.toHaveBeenCalled();

  notePlan("fake-k2", { kind: "planAccess", access: "usage", plan: null });
  forgetPlan("fake-k1");
  expect(planSeen("fake-k1"), "forgotten on close").toEqual({
    access: null,
    plan: null,
    limits: [],
  });
  expect(planSeen("fake-k2").access, "the other session keeps its own").toBe("usage");
});

const IMPORT =
  /(?:^|\n)\s*(?:import|export)\s+(type\s+)?([^;'"]*?)\s*from\s*["']([^"']+)["']|(?:^|\n)\s*import\s+["']([^"']+)["']/g;

const resolve = (from: string, spec: string): string | null => {
  if (!spec.startsWith(".")) return null;
  const dir = from.slice(0, from.lastIndexOf("/") + 1);
  const parts: string[] = [];
  for (const part of `${dir}${spec}`.split("/")) {
    if (part === "..") parts.pop();
    else if (part !== "." && part !== "") parts.push(part);
  }
  const base = parts.join("/");
  for (const c of [base, `${base}.ts`, `${base}.tsx`, `${base}/index.ts`, `${base}/index.tsx`]) {
    if (/\.tsx?$/.test(c) && existsSync(`${src}${c}`)) return c;
  }
  return null;
};

const reached = (from: string): Set<string> => {
  const seen = new Set<string>();
  const todo = [from];
  while (todo.length > 0) {
    const file = todo.pop() as string;
    if (seen.has(file)) continue;
    seen.add(file);
    for (const m of read(file).matchAll(IMPORT)) {
      const [, typeOnly, names, spec, bare] = m;
      if (typeOnly) continue;
      const list = (names ?? "")
        .replace(/[{}]/g, "")
        .split(",")
        .map((s) => s.trim());
      if (!bare && names?.startsWith("{") && list.every((s) => s === "" || s.startsWith("type ")))
        continue;
      const next = resolve(file, (spec ?? bare) as string);
      if (next) todo.push(next);
    }
  }
  return seen;
};

test("the_plan_slot_is_lazy", () => {
  for (const file of ["chat/planSeen.ts", "chat/planLimits/PlanLimitsSlot.tsx"]) {
    expect(existsSync(`${src}${file}`), `${file} exists`).toBe(true);
  }
  expect(existsSync(`${src}chat/planLimits/PlanLimits.tsx`), "the lazy module exists").toBe(true);
  const initial = reached("main.tsx");
  expect(initial.has("workspace/Workspace.tsx"), [...initial].join(", ")).toBe(true);
  expect(initial.has("chat/planSeen.ts"), "the store is in the first chunk").toBe(true);
  expect(
    [...initial].filter((f) => /(^|\/)PlanLimits\.tsx?$/.test(f)),
    "the first chunk imports no PlanLimits code",
  ).toEqual([]);
  expect(read("chat/planLimits/PlanLimitsSlot.tsx")).toMatch(
    /import\(\s*["']\.\/PlanLimits(\.tsx)?["']\s*\)/,
  );
  expect(read("workspace/Workspace.tsx")).toMatch(/notePlan/);
  expect(JSON.parse(readFileSync(`${budgets}PlanLimits.json`, "utf8"))).toEqual({ kb: 3 });
});

test("the_plan_slot_is_lazy: the slot loads its module when shown", async () => {
  const { PlanLimitsSlot } = await import("../../src/chat/planLimits/PlanLimitsSlot");
  await act(async () => {
    await new Promise((r) => setTimeout(r, 20));
  });
  expect(state.loads, "importing the slot loads no PlanLimits code").toBe(0);

  render(
    createElement(PlanLimitsSlot, { sessionKey: "fake-k1", connection: "inherit", place: "line" }),
  );
  await waitFor(() => expect(state.loads).toBe(1), { timeout: 5000 });
  await screen.findByRole("note", { name: "fake plan limits" });
  expect(state.props.at(-1)).toMatchObject({
    sessionKey: "fake-k1",
    connection: "inherit",
    place: "line",
  });

  cleanup();
  render(createElement(PlanLimitsSlot, { connection: "fake-conn", kind: "gateway", place: "row" }));
  await screen.findByRole("note", { name: "fake plan limits" });
  expect(state.loads, "the module loads once").toBe(1);
  expect(state.props.at(-1)).toMatchObject({
    connection: "fake-conn",
    kind: "gateway",
    place: "row",
  });
});
