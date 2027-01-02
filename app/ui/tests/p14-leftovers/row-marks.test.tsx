import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { defaultRow, QUIT_LINE, type Record13, record } from "../p13-interrupted/helpers";
import { deferred } from "../p13-node/helpers";
import { p13Api } from "../p13-quit/helpers";
import { installMatchMedia, resetEnvironment } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

vi.setConfig({ testTimeout: 20_000 });

const PAST = /Fake past work/;
const OTHER = /Fake other work/;

beforeEach(() => {
  vi.resetModules();
  resetEnvironment();
  installMatchMedia(false);
  resetApi();
  p13Api();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

// A fresh window each time: the interrupted list is asked once per window.
const renderApp = async (list: Promise<Record13[]>) => {
  await import("../../src/api");
  mocks.listSessions.mockResolvedValue([
    defaultRow("fake-sid-9"),
    defaultRow("fake-sid-8", { title: "Fake other work", updatedMs: 50 }),
  ]);
  mocks.interruptedList = vi.fn(() => list);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
  const App = (await import("../../src/App")).default;
  render(<App />);
};

const named = (el: HTMLElement) =>
  (el.getAttribute("aria-describedby") ?? "").split(/\s+/).filter(Boolean);

const missing = (el: HTMLElement) => named(el).filter((id) => document.getElementById(id) === null);

const settle = () =>
  act(async () => {
    await new Promise((r) => setTimeout(r, 50));
  });

test("no_record_names_no_mark", async () => {
  const list = deferred<Record13[]>();
  await renderApp(list.promise);
  const past = await screen.findByRole("option", { name: PAST });
  const other = screen.getByRole("option", { name: OTHER });
  await settle();
  expect(missing(past), "before the list answers").toEqual([]);
  expect(missing(other), "before the list answers").toEqual([]);
  expect(past).not.toHaveAccessibleDescription(/Interrupted/);

  await act(async () => {
    list.resolve([record({ agentId: "claude-code", agentSessionId: "fake-sid-9" })]);
    await list.promise;
  });
  await waitFor(() => expect(past).toHaveAccessibleDescription(/Interrupted/));
  await settle();
  const row = screen.getByRole("option", { name: OTHER });
  expect(missing(row), "a row with no record").toEqual([]);
  expect(row).not.toHaveAccessibleDescription(/Interrupted/);
  expect(mocks.interruptedList).toHaveBeenCalledTimes(1);
});

test("a_record_names_its_mark", async () => {
  await renderApp(
    Promise.resolve([record({ agentId: "claude-code", agentSessionId: "fake-sid-9" })]),
  );
  const past = await screen.findByRole("option", { name: PAST });
  await waitFor(() => expect(past).toHaveAccessibleDescription(/Interrupted/));
  expect(missing(past)).toEqual([]);
  const marks = named(past).filter((id) =>
    (document.getElementById(id)?.textContent ?? "").includes("Interrupted"),
  );
  expect(marks, "one id names the interrupted mark").toHaveLength(1);

  fireEvent.click(past);
  await screen.findByText(QUIT_LINE);
  fireEvent.click(screen.getByRole("button", { name: "Dismiss" }));
  await waitFor(() => expect(screen.queryByText(QUIT_LINE)).toBeNull());
  const after = await screen.findByRole("option", { name: PAST });
  await waitFor(() => expect(after).not.toHaveAccessibleDescription(/Interrupted/));
  expect(missing(after), "a dismissed record names no mark").toEqual([]);
  expect(named(after)).not.toContain(marks[0]);
});
