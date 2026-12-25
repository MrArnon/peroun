import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetApi } from "../workspace/helpers";

type Problem = Record<string, unknown> | null;

const notify = vi.hoisted(() => ({
  sendTestNotification: vi.fn(),
  lastNotifyProblem: vi.fn(),
  onNotifyProblem: vi.fn(),
  listeners: [] as ((p: Problem) => void)[],
}));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/notify", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  sendTestNotification: notify.sendTestNotification,
  lastNotifyProblem: notify.lastNotifyProblem,
  onNotifyProblem: notify.onNotifyProblem,
}));
await import("../../src/api");

const BUTTON = "Send a test notification";
const CHECKBOX = "Notify me when a session needs me or finishes";
const HINT =
  "When a session is out of view: Peroun is in the background, or the session's tab is not showing. A notification shows the session name and its state, never what was said.";
const BLOCKED =
  "Blocked by the system. Allow notifications for Peroun in your system's notification settings, then try again.";
const PHRASES = {
  noService: "no notification service is running",
  refused: "the system refused it",
  timedOut: "the system did not answer in time",
  unavailable: "Peroun could not reach the system's notifications",
} as const;
const AT = Date.UTC(2026, 0, 2, 3, 4, 5);

const renderSettings = async () => {
  const mod = (await import("../../src/workspace/SettingsView")) as unknown as Record<
    string,
    ComponentType | undefined
  >;
  const SettingsView = mod.SettingsView ?? mod.default;
  if (!SettingsView) throw new Error("SettingsView is not exported");
  return render(<SettingsView />);
};

const deferred = <T,>() => {
  let resolve: (value: T) => void = () => {};
  const promise = new Promise<T>((r) => {
    resolve = r;
  });
  return { promise, resolve };
};

const statuses = () => screen.queryAllByRole("status");

// The innermost element whose whole text matches, so a line split by inline markup still counts.
const linesMatching = (re: RegExp) =>
  Array.from(document.body.querySelectorAll("*")).filter(
    (el) =>
      re.test((el.textContent ?? "").replace(/\s+/g, " ").trim()) &&
      !Array.from(el.children).some((c) =>
        re.test((c.textContent ?? "").replace(/\s+/g, " ").trim()),
      ),
  );

const PROBLEM_LINE = /The last notification, at .+?, was/;

const tell = (problem: Problem) =>
  act(() => {
    for (const fn of notify.listeners) fn(problem);
  });

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  notify.listeners.length = 0;
  notify.sendTestNotification.mockReset().mockResolvedValue({ outcome: "sent" });
  notify.lastNotifyProblem.mockReset().mockReturnValue(null);
  notify.onNotifyProblem.mockReset().mockImplementation((fn: (p: Problem) => void) => {
    notify.listeners.push(fn);
    return () => {
      const i = notify.listeners.indexOf(fn);
      if (i >= 0) notify.listeners.splice(i, 1);
    };
  });
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

const pressAndRead = async () => {
  await renderSettings();
  fireEvent.click(screen.getByRole("button", { name: BUTTON }));
  let text = "";
  await waitFor(() => {
    const filled = statuses().filter((s) => (s.textContent ?? "").trim() !== "");
    expect(filled.length).toBeGreaterThan(0);
    text = (filled[filled.length - 1].textContent ?? "").replace(/\s+/g, " ").trim();
  });
  return text;
};

test("test_button_reports_sent_with_hint", async () => {
  localStorage.setItem("peroun.notifications", "false");
  const text = await pressAndRead();
  expect(notify.sendTestNotification).toHaveBeenCalledTimes(1);
  expect(text.startsWith("Sent.")).toBe(true);
  expect(text).toContain("your system's notification settings");
});

test("test_button_reports_blocked_with_hint", async () => {
  notify.sendTestNotification.mockResolvedValue({ outcome: "blocked" });
  expect(await pressAndRead()).toBe(BLOCKED);
});

test("test_button_reports_failure_reason", async () => {
  for (const [reason, phrase] of Object.entries(PHRASES)) {
    const answer = deferred<unknown>();
    notify.sendTestNotification.mockReset().mockReturnValue(answer.promise);
    await renderSettings();
    const button = screen.getByRole("button", { name: BUTTON });
    fireEvent.click(button);

    await waitFor(() => expect(button).toBeDisabled());
    expect(button).toHaveAttribute("aria-busy", "true");

    await act(async () => {
      answer.resolve({ outcome: "failed", reason });
      await answer.promise;
    });
    await waitFor(() =>
      expect(statuses().map((s) => (s.textContent ?? "").trim())).toContain(`Not sent: ${phrase}.`),
    );
    expect(button).toBeEnabled();
    expect(button).not.toHaveAttribute("aria-busy", "true");
    expect(linesMatching(PROBLEM_LINE)).toHaveLength(0);
    cleanup();
  }
});

test("problem_line_follows_the_last_attempt", async () => {
  await renderSettings();
  expect(linesMatching(PROBLEM_LINE)).toHaveLength(0);
  expect(notify.listeners.length).toBeGreaterThan(0);

  tell({ at: AT, outcome: "failed", reason: "refused" });
  await waitFor(() =>
    expect(
      linesMatching(/^The last notification, at .+, was not shown: the system refused it\.$/),
    ).toHaveLength(1),
  );

  tell({ at: AT, outcome: "blocked" });
  await waitFor(() =>
    expect(
      linesMatching(
        /^The last notification, at .+, was blocked by the system\. Allow notifications for Peroun in your system's notification settings\.$/,
      ),
    ).toHaveLength(1),
  );
  expect(linesMatching(/was not shown/)).toHaveLength(0);

  tell(null);
  await waitFor(() => expect(linesMatching(PROBLEM_LINE)).toHaveLength(0));
});

test("hint_describes_out_of_view", async () => {
  await renderSettings();
  expect(screen.getByRole("checkbox", { name: CHECKBOX })).toHaveAccessibleDescription(HINT);
});

test("status_region_mounted_empty", async () => {
  await renderSettings();
  const before = statuses();
  const empty = before.filter((s) => (s.textContent ?? "").trim() === "");
  expect(empty.length).toBeGreaterThan(0);
  expect(notify.sendTestNotification).not.toHaveBeenCalled();

  fireEvent.click(screen.getByRole("button", { name: BUTTON }));
  await waitFor(() =>
    expect(empty.some((s) => (s.textContent ?? "").trim().startsWith("Sent."))).toBe(true),
  );
});
