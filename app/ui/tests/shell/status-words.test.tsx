import { act, cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

vi.mock("../../src/api", () => ({
  listSessions: vi.fn(),
  searchSessions: vi.fn(),
  sessionChildren: vi.fn(),
  indexStatus: vi.fn(),
  onIndexUpdated: vi.fn(),
}));

import * as api from "../../src/api";
import { SessionSidebar } from "../../src/SessionSidebar";
import { StatusBar } from "../../src/StatusBar";
import { relativeTime } from "../../src/time";
import { LiveSessions } from "../../src/workspace/LiveSessions";

const NOW = Date.UTC(2026, 5, 15, 12, 0, 0);

beforeEach(() => {
  vi.useFakeTimers({ now: NOW });
  vi.mocked(api.listSessions).mockResolvedValue([]);
  vi.mocked(api.searchSessions).mockResolvedValue([]);
  vi.mocked(api.sessionChildren).mockResolvedValue([]);
  vi.mocked(api.indexStatus).mockResolvedValue({
    indexing: false,
    filesDone: 0,
    filesTotal: 0,
    sessions: 3,
    lastError: null,
  });
  vi.mocked(api.onIndexUpdated).mockReturnValue(() => {});
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const flush = () =>
  act(async () => {
    await vi.runOnlyPendingTimersAsync();
  });

const live = (key: string, cwd: string, state: api.LiveSession["state"]): api.LiveSession => ({
  key,
  cwd,
  resumeId: null,
  agentSessionId: null,
  profileId: null,
  state,
});

const noop = () => {};

test("live_rows_show_a_status_word_unless_a_marker_says_it", () => {
  render(
    <LiveSessions
      sessions={[
        live("a", "/work/alpha", "running"),
        live("b", "/work/beta", "ready"),
        live("c", "/work/gamma", "starting"),
        live("d", "/work/delta", "waiting"),
        live("e", "/work/eps", "ready"),
      ]}
      attention={{ d: "needsYou", e: "finished" }}
      onOpen={noop}
      onDismiss={noop}
      onClearClosed={noop}
    />,
  );
  const row = (name: string) => screen.getByRole("button", { name });

  expect(within(row("alpha — Running")).getByText("Running")).toHaveClass("live-state");
  expect(within(row("beta — Ready")).getByText("Ready")).toHaveClass("live-state");
  expect(within(row("gamma — Starting")).getByText("Starting")).toBeInTheDocument();

  const waiting = row("delta — Needs you");
  expect(within(waiting).getAllByText("Needs you")).toHaveLength(1);
  expect(waiting.querySelector(".live-state")).toBeNull();
  expect(waiting).not.toHaveAttribute("aria-describedby");

  const finished = row("eps — Ready");
  expect(finished.querySelector(".live-state")).toBeNull();
  expect(finished).toHaveAccessibleDescription("Finished");
});

test("starting_and_closed_dots_differ_in_class", () => {
  render(
    <LiveSessions
      sessions={[live("c", "/work/gamma", "starting"), live("z", "/work/zeta", "closed")]}
      attention={{}}
      onOpen={noop}
      onDismiss={noop}
      onClearClosed={noop}
    />,
  );
  const dot = (name: string) => screen.getByRole("button", { name }).querySelector(".status-dot");
  expect(dot("gamma — Starting")).toHaveClass("status-starting");
  expect(dot("zeta — Closed")).toHaveClass("status-closed");
});

test("history_rows_show_relative_time_and_branch", async () => {
  vi.mocked(api.listSessions).mockResolvedValue([
    {
      id: "s1",
      parentId: null,
      title: "Fix the parser",
      cwd: "/work/alpha",
      gitBranch: "feature/parse",
      updatedMs: NOW - 3 * 3_600_000,
      userMessages: 1,
      childCount: 0,
    },
    {
      id: "s2",
      parentId: null,
      title: "No branch here",
      cwd: "/work/alpha",
      gitBranch: null,
      updatedMs: NOW - 2 * 86_400_000,
      userMessages: 1,
      childCount: 0,
    },
  ]);
  render(<SessionSidebar />);
  await flush();

  const first = screen.getByRole("option", { name: "Fix the parser" });
  const hours = relativeTime(NOW - 3 * 3_600_000, NOW);
  expect(first.querySelector(".session-meta")).toHaveTextContent(`${hours} · feature/parse`);
  expect(first).toHaveAccessibleDescription(`${hours} feature/parse`);

  const second = screen.getByRole("option", { name: "No branch here" });
  expect(second.querySelector(".session-meta")).toHaveTextContent(
    relativeTime(NOW - 2 * 86_400_000, NOW),
  );
});

test("relative_time_picks_the_largest_unit", () => {
  const rtf = new Intl.RelativeTimeFormat(undefined, { numeric: "auto" });
  expect(relativeTime(NOW, NOW)).toBe(rtf.format(0, "second"));
  expect(relativeTime(NOW - 5 * 60_000, NOW)).toBe(rtf.format(-5, "minute"));
  expect(relativeTime(NOW - 90 * 60_000, NOW)).toBe(rtf.format(-1, "hour"));
  expect(relativeTime(NOW - 86_400_000, NOW)).toBe(rtf.format(-1, "day"));
  expect(relativeTime(NOW - 14 * 86_400_000, NOW)).toBe(rtf.format(-2, "week"));
  expect(relativeTime(NOW - 400 * 86_400_000, NOW)).toBe(rtf.format(-1, "year"));
});

test("need_you_count_is_announced_in_the_status_region", async () => {
  const view = render(<StatusBar needYou={0} />);
  await flush();
  const region = screen.getByRole("status");
  expect(region).toHaveAttribute("aria-live", "polite");
  expect(region).not.toHaveTextContent("need you");

  view.rerender(<StatusBar needYou={2} />);
  expect(screen.getByRole("status")).toHaveTextContent("2 need you");
  expect(screen.getByRole("button", { name: "2 need you" })).toBeInTheDocument();
});
