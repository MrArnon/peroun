import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { readLastKnown, writeLastKnown } from "../../src/chat/planLimits/lastKnown";
import { forgetPlan } from "../../src/chat/planSeen";
import { feed, limit, NOW, nextSession, renderLine, renderRow } from "./helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const used: string[] = [];
const KEY = "peroun.planLimits.conn-fake-order";

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(NOW);
  localStorage.clear();
});

afterEach(() => {
  cleanup();
  for (const key of used.splice(0)) forgetPlan(key);
  vi.useRealTimers();
  localStorage.clear();
});

test("an_older_session_leaves_newer_values", async () => {
  const newer = NOW.getTime() - 60_000;
  writeLastKnown("conn-fake-order", [limit({ usedPercent: 80, seenAt: newer })]);
  const before = localStorage.getItem(KEY);
  vi.setSystemTime(NOW.getTime() + 3_600_000);

  const s = nextSession();
  used.push(s);
  feed(s, "plan", [limit({ usedPercent: 10, seenAt: newer - 3_600_000 })]);
  renderLine(s, "conn-fake-order");
  await screen.findByRole("button");
  expect(localStorage.getItem(KEY)).toBe(before);
  cleanup();

  const { container } = renderRow("conn-fake-order", "account");
  await waitFor(() => expect(container).toHaveTextContent(/20% left/));
});

test("newer_values_merge_per_window", () => {
  writeLastKnown("conn-fake-order", [
    limit({ window: "fiveHour", usedPercent: 10, seenAt: 1 }),
    limit({ window: "sevenDay", usedPercent: 50, seenAt: 5 }),
  ]);
  writeLastKnown("conn-fake-order", [
    limit({ window: "fiveHour", usedPercent: 30, seenAt: 3 }),
    limit({ window: "sevenDay", usedPercent: 20, seenAt: 2 }),
  ]);
  const got = readLastKnown("conn-fake-order")?.limits ?? [];
  expect(got.find((l) => l.window === "fiveHour")?.usedPercent).toBe(30);
  expect(got.find((l) => l.window === "sevenDay")?.usedPercent).toBe(50);
});

test("malformed_entries_are_dropped", async () => {
  const good = limit({ usedPercent: 40 });
  localStorage.setItem(
    KEY,
    JSON.stringify({
      limits: [null, "x", { ...good, seenAt: "soon" }, { ...good, resetsAt: "later" }, good],
      seenAt: 1,
    }),
  );
  expect(readLastKnown("conn-fake-order")?.limits).toEqual([good]);
  const { container } = renderRow("conn-fake-order", "account");
  await waitFor(() => expect(container).toHaveTextContent(/60% left/));
  expect(container).not.toHaveTextContent(/Invalid/);
});

test("the_popover_closes_on_an_outside_press", async () => {
  const s = nextSession();
  used.push(s);
  feed(s, "plan", [limit({ usedPercent: 38 }), limit({ window: "sevenDay", usedPercent: 71 })]);
  const { container } = renderLine(s);
  const button = await within(container).findByRole("button");
  expect(button).toHaveAttribute("aria-haspopup", "dialog");
  expect(button.getAttribute("aria-label")?.startsWith(button.textContent ?? "-")).toBe(true);

  act(() => fireEvent.click(button));
  const dialog = await screen.findByRole("dialog");
  expect(button).toHaveAttribute("aria-controls", dialog.id);
  act(() => fireEvent.pointerDown(dialog));
  expect(screen.getByRole("dialog")).toBeInTheDocument();
  act(() => fireEvent.pointerDown(document.body));
  expect(screen.queryByRole("dialog")).toBeNull();

  act(() => fireEvent.click(button));
  await screen.findByRole("dialog");
  act(() => fireEvent.keyDown(document.body, { key: "Escape" }));
  expect(screen.queryByRole("dialog")).toBeNull();
});
