import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { writeLastKnown } from "../../src/chat/planLimits/lastKnown";
import { PLAN_LIMIT_LOW, tightest } from "../../src/chat/planLimits/PlanLimits";
import { PlanLimitsSlot } from "../../src/chat/planLimits/PlanLimitsSlot";
import { forgetPlan } from "../../src/chat/planSeen";
import {
  clock,
  colouredSelectors,
  feed,
  limit,
  NOW,
  nextSession,
  PAST_1100,
  renderLine,
  renderRow,
  resetPhrase,
  TODAY_2140,
  TOMORROW_0915,
  withoutTime,
} from "./helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const used: string[] = [];
const session = () => {
  const key = nextSession();
  used.push(key);
  return key;
};

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(NOW);
  localStorage.clear();
});

afterEach(() => {
  cleanup();
  for (const key of used.splice(0)) forgetPlan(key);
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  localStorage.clear();
});

async function openPopover(button: HTMLElement): Promise<HTMLElement> {
  act(() => {
    fireEvent.click(button);
  });
  return screen.findByRole("heading", { name: "Plan limits" });
}

// The nearest element around the heading that holds every row named.
function popoverText(heading: HTMLElement, last: string): string {
  let el: HTMLElement | null = heading;
  while (el && !(el.textContent ?? "").includes(last)) el = el.parentElement;
  expect(el, `no popover around the heading holds ${last}`).not.toBeNull();
  return el?.textContent ?? "";
}

// Each row's text, cut at the next row's window word.
function rowsOf(text: string, names: Record<string, RegExp>): Record<string, string> {
  const at = Object.entries(names)
    .map(([name, re]) => ({ name, i: text.search(re) }))
    .sort((a, b) => a.i - b.i);
  const out: Record<string, string> = {};
  at.forEach(({ name, i }, k) => {
    out[name] = i < 0 ? "" : text.slice(i, k + 1 < at.length ? at[k + 1].i : undefined);
  });
  return out;
}

test("usage_based_says_no_plan_limit", async () => {
  const s = session();
  feed(s, "usage", null);
  renderLine(s);
  expect(await screen.findByText("Usage-based: no plan limit")).toBeInTheDocument();
  expect(document.body).not.toHaveTextContent(/% left|Plan limits: not reported yet/);
  cleanup();

  for (const kind of ["anthropicApiKey", "gateway", "bedrock", "vertex"]) {
    const connection = `conn-fake-${kind}`;
    writeLastKnown(connection, [limit({ usedPercent: 40 })]);
    const { container } = renderRow(connection, kind);
    expect(await within(container).findByText("Usage-based: no plan limit")).toBeInTheDocument();
    expect(container).not.toHaveTextContent(/60% left/);
    cleanup();
  }
});

test("the_line_shows_the_tightest_limit", async () => {
  const five = limit({ window: "fiveHour", usedPercent: 38 });
  const week = limit({ window: "sevenDay", usedPercent: 71 });
  expect(tightest([five, week])).toEqual(week);
  expect(tightest([week, five])).toEqual(week);
  const reached = limit({ window: "sevenDay", usedPercent: 20, status: "reached" });
  expect(tightest([limit({ usedPercent: 95 }), reached])).toEqual(reached);
  expect(tightest([])).toBeNull();

  const s = session();
  feed(s, null, [five, week]);
  renderLine(s);
  const button = await screen.findByRole("button");
  expect(button).toHaveTextContent(new RegExp(`Weekly: 29% left · resets ${clock(21, 40)}`));
  expect(button).not.toHaveTextContent("62% left");

  feed(s, null, [limit({ window: "fiveHour", usedPercent: 80 })]);
  expect(await screen.findByRole("button")).toHaveTextContent(/5-hour: 20% left/);

  const u = session();
  feed(u, "unknown", [five]);
  const { container } = renderLine(u);
  expect(await within(container).findByRole("button")).toHaveTextContent(/5-hour: 62% left/);
});

test("the_popover_lists_every_window", async () => {
  const s = session();
  feed(
    s,
    "plan",
    [
      limit({ window: "other", label: "fakewindow", usedPercent: 10 }),
      limit({ window: "overage", label: null, usedPercent: null, resetsAt: null }),
      limit({ window: "sevenDayModel", label: "fakemodel", usedPercent: null }),
      limit({ window: "overage", label: "seven_day_overage_included", usedPercent: 5 }),
      limit({ window: "sevenDay", usedPercent: 12, resetsAt: TOMORROW_0915 }),
      limit({ window: "fiveHour", usedPercent: 38 }),
    ],
    "fakeplanname",
  );
  renderLine(s);
  const heading = await openPopover(await screen.findByRole("button"));
  const text = popoverText(heading, "fakewindow");
  const at = (re: RegExp) => text.search(re);
  const order = [
    at(/5-hour/),
    at(/Weekly(?!,)/),
    at(/Weekly, fakemodel/),
    Math.min(at(/Extra usage, weekly/), at(/Extra usage(?!, weekly)/)),
    Math.max(at(/Extra usage, weekly/), at(/Extra usage(?!, weekly)/)),
    at(/fakewindow/),
  ];
  for (const i of order) expect(i).toBeGreaterThanOrEqual(0);
  expect([...order].sort((a, b) => a - b)).toEqual(order);

  const rows = rowsOf(text, {
    five: /5-hour/,
    week: /Weekly(?!,)/,
    model: /Weekly, fakemodel/,
    extraWeek: /Extra usage, weekly/,
    extra: /Extra usage(?!, weekly)/,
    other: /fakewindow/,
  });
  expect(rows.five).toMatch(new RegExp(`62% left.*resets ${clock(21, 40)}`));
  expect(rows.week).toMatch(/88% left/);
  expect(rows.model).toMatch(/Not reported yet/);
  expect(rows.extraWeek).toMatch(/95% left/);
  expect(rows.extra).toMatch(/Not reported yet/);
  expect(rows.other).toMatch(/90% left/);
  for (const row of Object.values(rows)) expect(row).toMatch(new RegExp(`seen ${clock(12, 4)}`));

  expect(document.body).not.toHaveTextContent(/fakeplanname/);
  expect(document.body).not.toHaveTextContent(/claude|anthropic|sonnet|opus|haiku/i);
});

test("unknown_fields_say_not_reported_yet", async () => {
  const plain = session();
  feed(plain, "plan", null);
  const quiet = session();
  feed(quiet, "unknown", null);
  const { container: unknownBox } = render(
    <PlanLimitsSlot sessionKey={quiet} connection="conn-fake-quiet" place="line" />,
  );
  renderLine(plain);
  expect(await screen.findByText(/Plan limits: not reported yet/)).toBeInTheDocument();
  expect(unknownBox.textContent).toBe("");
  expect(within(unknownBox).queryByRole("button")).toBeNull();
  cleanup();

  const s = session();
  feed(s, "plan", [
    limit({ window: "fiveHour", usedPercent: 95, resetsAt: PAST_1100 }),
    limit({ window: "sevenDay", usedPercent: 60 }),
    limit({ window: "sevenDayModel", label: "fakemodel", usedPercent: null, resetsAt: null }),
    limit({ window: "other", label: "fakewindow", usedPercent: null }),
  ]);
  renderLine(s);
  const button = await screen.findByRole("button");
  expect(button).toHaveTextContent(/Weekly: 40% left/);
  expect(button).not.toHaveTextContent(/5% left|5-hour/);

  const text = popoverText(await openPopover(button), "fakewindow");
  const rows = rowsOf(text, {
    five: /5-hour/,
    week: /Weekly(?!,)/,
    model: /Weekly, fakemodel/,
    other: /fakewindow/,
  });
  expect(rows.five).toMatch(/Not reported yet/);
  expect(rows.five).not.toMatch(/5% left/);
  expect(rows.week).toMatch(/40% left/);
  expect(rows.model).toMatch(/Not reported yet/);
  expect(rows.other).toMatch(/Not reported yet/);
  cleanup();

  writeLastKnown("conn-fake-passed", [limit({ usedPercent: 95, resetsAt: PAST_1100 })]);
  const { container } = renderRow("conn-fake-passed", "inherit");
  expect(await within(container).findByText(/Not reported yet/)).toBeInTheDocument();
  expect(container).not.toHaveTextContent(/5% left/);
});

async function lineIn(sessionKey: string): Promise<HTMLElement> {
  const { container } = renderLine(sessionKey);
  return within(container).findByRole("button");
}

test("nearly_used_warns_in_words_and_colour", async () => {
  expect(PLAN_LIMIT_LOW).toBe(10);
  const low = session();
  feed(low, "plan", [limit({ usedPercent: 90.1 })]);
  const edge = session();
  feed(edge, "plan", [limit({ usedPercent: 90 })]);
  const warned = session();
  feed(warned, "plan", [limit({ usedPercent: 50, status: "warning" })]);

  const lowLine = await lineIn(low);
  const edgeLine = await lineIn(edge);
  const warnedLine = await lineIn(warned);
  expect(lowLine).toHaveTextContent(/nearly used/);
  expect(warnedLine).toHaveTextContent(/nearly used/);
  expect(edgeLine).not.toHaveTextContent(/nearly used/);

  const calm = colouredSelectors(edgeLine);
  for (const line of [lowLine, warnedLine]) {
    const extra = [...colouredSelectors(line)].filter((sel) => !calm.has(sel));
    expect(extra, "a coloured rule marks the warned line only").not.toHaveLength(0);
  }
});

test("a_reached_limit_names_its_reset", async () => {
  const notify = vi.fn();
  vi.stubGlobal("Notification", Object.assign(notify, { permission: "granted" }));
  const s = session();
  feed(s, "plan", [
    limit({ window: "sevenDay", usedPercent: 90 }),
    limit({ window: "fiveHour", usedPercent: null, status: "reached", resetsAt: TODAY_2140 }),
  ]);
  renderLine(s);
  const button = await screen.findByRole("button");
  expect(button).toHaveTextContent(new RegExp(`5-hour limit reached · resets ${clock(21, 40)}`));
  expect(notify).not.toHaveBeenCalled();
});

test("reset_times_carry_the_day_when_not_today", async () => {
  const later = session();
  feed(later, "plan", [limit({ usedPercent: 38, resetsAt: TOMORROW_0915 })]);
  const today = session();
  feed(today, "plan", [limit({ usedPercent: 38, resetsAt: TODAY_2140 })]);

  const laterText = (await lineIn(later)).textContent ?? "";
  const todayText = (await lineIn(today)).textContent ?? "";
  const laterPhrase = resetPhrase(laterText);
  expect(laterPhrase).toMatch(new RegExp(clock(9, 15)));
  expect(withoutTime(laterPhrase, 9, 15)).toMatch(/[A-Za-z]{2,}|\d/);
  const todayPhrase = resetPhrase(todayText);
  expect(todayPhrase).toMatch(new RegExp(clock(21, 40)));
  expect(withoutTime(todayPhrase, 21, 40)).toBe("");
});

test("the_line_is_accessible", async () => {
  const s = session();
  feed(s, "plan", [
    limit({ window: "fiveHour", usedPercent: 38 }),
    limit({ window: "sevenDay", usedPercent: 71 }),
    limit({ window: "sevenDayModel", label: "fakemodel", usedPercent: null }),
  ]);
  renderLine(s);
  const button = await screen.findByRole("button");
  expect(button.tagName).toBe("BUTTON");
  for (const part of [/5-hour/, /62% left/, /Weekly(?!,)/, /29% left/, /Weekly, fakemodel/]) {
    expect(button).toHaveAccessibleName(part);
  }
  button.focus();
  expect(button).toHaveFocus();
  expect(await openPopover(button)).toBeVisible();
});
