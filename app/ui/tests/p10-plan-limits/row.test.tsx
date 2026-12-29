import { cleanup, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { readLastKnown, writeLastKnown } from "../../src/chat/planLimits/lastKnown";
import { forgetPlan } from "../../src/chat/planSeen";
import { clock, feed, limit, NOW, nextSession, renderLine, renderRow } from "./helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const used: string[] = [];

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
  localStorage.clear();
});

const SEEN = new RegExp(`seen ${`(?:${clock(12, 0)}|${clock(12, 4)})`}`);

test("the_row_shows_last_known_values", async () => {
  const five = limit({ window: "fiveHour", usedPercent: 38 });
  const week = limit({ window: "sevenDay", usedPercent: 71 });
  writeLastKnown("conn-fake-row", [five, week]);
  expect(localStorage.getItem("peroun.planLimits.conn-fake-row")).not.toBeNull();
  const known = readLastKnown("conn-fake-row");
  expect(known?.limits).toEqual([five, week]);
  expect(typeof known?.seenAt).toBe("number");
  expect(readLastKnown("conn-fake-none")).toBeNull();

  const { container } = renderRow("conn-fake-row", "inherit");
  await waitFor(() => expect(container).toHaveTextContent(/29% left/));
  expect(container).toHaveTextContent(/Weekly/);
  expect(container).toHaveTextContent(SEEN);
  expect(container).not.toHaveTextContent(/Usage-based/);
  cleanup();

  const s = nextSession();
  used.push(s);
  feed(s, "plan", [five, week]);
  renderLine(s, "conn-fake-written");
  await screen.findByRole("button");
  await waitFor(() => expect(readLastKnown("conn-fake-written")?.limits).toHaveLength(2));
  expect(localStorage.getItem("peroun.planLimits.conn-fake-written")).not.toBeNull();
  cleanup();

  const { container: account } = renderRow("conn-fake-written", "account");
  await waitFor(() => expect(account).toHaveTextContent(/29% left/));
  expect(account).toHaveTextContent(SEEN);
});

test("refused_storage_shows_not_reported_yet", async () => {
  vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
    throw new DOMException("refused", "SecurityError");
  });
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new DOMException("refused", "QuotaExceededError");
  });
  expect(() => writeLastKnown("conn-fake-refused", [limit()])).not.toThrow();
  expect(readLastKnown("conn-fake-refused")).toBeNull();

  const { container } = renderRow("conn-fake-refused", "inherit");
  expect(await within(container).findByText(/Not reported yet/)).toBeInTheDocument();
  expect(container).not.toHaveTextContent(/% left/);
});

test("last_known_is_capped", () => {
  const many = (n: number) =>
    Array.from({ length: n }, (_, i) =>
      limit({ window: "other", label: `fakewindow${i}`, usedPercent: i }),
    );
  writeLastKnown("conn-fake-sixteen", many(16));
  expect(readLastKnown("conn-fake-sixteen")?.limits).toHaveLength(16);
  writeLastKnown("conn-fake-seventeen", many(17));
  const kept = readLastKnown("conn-fake-seventeen")?.limits ?? [];
  expect(kept).toHaveLength(16);
  const stored = JSON.stringify(localStorage.getItem("peroun.planLimits.conn-fake-seventeen"));
  expect(stored.match(/fakewindow\d+/g)?.length ?? 0).toBeLessThanOrEqual(16);
});
