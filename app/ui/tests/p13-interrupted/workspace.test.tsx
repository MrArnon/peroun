import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { p13Api } from "../p13-quit/helpers";
import { installMatchMedia, resetEnvironment } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";
import { defaultRow, QUIT_LINE, record } from "./helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

vi.setConfig({ testTimeout: 20_000 });

const PAST = /Fake past work/;
const OTHER = /Fake other work/;

beforeEach(() => {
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
const renderApp = async () => {
  await import("../../src/api");
  mocks.listSessions.mockResolvedValue([
    defaultRow("fake-sid-9"),
    defaultRow("fake-sid-8", { title: "Fake other work", updatedMs: 50 }),
  ]);
  mocks.interruptedList = vi
    .fn()
    .mockResolvedValue([record({ agentId: "claude-code", agentSessionId: "fake-sid-9" })]);
  const App = (await import("../../src/App")).default;
  render(<App />);
};

test("a_transcript_session_shows_its_line", async () => {
  await renderApp();
  fireEvent.click(await screen.findByRole("option", { name: PAST }));
  const line = await screen.findByText(QUIT_LINE);
  expect(line.closest('[role="status"]')).not.toBeNull();
  const transcriptAction = await screen.findByRole("button", { name: "Continue in chat" });
  expect(
    line.compareDocumentPosition(transcriptAction) & Node.DOCUMENT_POSITION_FOLLOWING,
    "the line sits above the transcript",
  ).toBeTruthy();
  for (const name of ["Resume", "Resume and continue", "Dismiss"]) {
    expect(screen.getAllByRole("button", { name }).length).toBeGreaterThan(0);
  }

  expect(screen.getAllByText(QUIT_LINE)).toHaveLength(1);
});

test("the_mark_describes_the_row", async () => {
  await renderApp();
  const past = await screen.findByRole("option", { name: PAST });
  await waitFor(() => expect(past).toHaveAccessibleDescription(/Interrupted/));
  const other = screen.getByRole("option", { name: OTHER });
  expect(other).not.toHaveAccessibleDescription(/Interrupted/);
  expect(mocks.interruptedList).toHaveBeenCalledTimes(1);
});
