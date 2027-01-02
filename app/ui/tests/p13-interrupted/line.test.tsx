import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia } from "../theme/harness";
import { mocks } from "../workspace/helpers";
import {
  CRASH_LINE,
  DELETED,
  defaultRow,
  FILL,
  FOLDER,
  flush,
  listedRow,
  loadLine,
  NO_RESUME,
  QUIT_LINE,
  record,
} from "./helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

beforeEach(() => {
  localStorage.clear();
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const handlers = () => ({ onResume: vi.fn(), onResumeAndFill: vi.fn() });

const resume = () => screen.getByRole("button", { name: "Resume" });
const resumeAndContinue = () => screen.getByRole("button", { name: "Resume and continue" });
const dismiss = () => screen.getByRole("button", { name: "Dismiss" });

const inStatus = (el: HTMLElement) => expect(el.closest('[role="status"]')).not.toBeNull();

const noLine = async () => {
  await waitFor(() => expect(mocks.interruptedList).toHaveBeenCalled());
  await flush();
  expect(screen.queryByText(/^Interrupted/)).toBeNull();
  expect(screen.queryByRole("button", { name: "Dismiss" })).toBeNull();
};

test("a_quit_record_shows_its_line", async () => {
  const { Line } = await loadLine([record({ quit: true })]);
  const h = handlers();
  render(<Line row={listedRow()} canResume {...h} />);
  const line = await screen.findByText(QUIT_LINE);
  inStatus(line);
  expect(screen.queryByText(CRASH_LINE)).toBeNull();
  for (const button of [resume(), resumeAndContinue(), dismiss()]) {
    expect(button).not.toHaveAttribute("aria-disabled", "true");
  }

  fireEvent.click(resume());
  expect(h.onResume).toHaveBeenCalledTimes(1);
  expect(h.onResumeAndFill).not.toHaveBeenCalled();
  await waitFor(() =>
    expect(mocks.interruptedDismiss).toHaveBeenCalledWith("fake-agent", FOLDER, "fake-sid-1"),
  );
  await waitFor(() => expect(screen.queryByText(QUIT_LINE)).toBeNull());
});

test("another_folder_shows_no_line", async () => {
  const { Line } = await loadLine([record({ folder: "/fake/other" })]);
  render(<Line row={listedRow()} canResume {...handlers()} />);
  await noLine();
});

test("a_default_agent_row_matches_a_claude_code_record", async () => {
  const { Line } = await loadLine([
    record({ agentId: "claude-code", agentSessionId: "fake-sid-9", quit: true }),
  ]);
  render(<Line row={defaultRow("fake-sid-9")} canResume {...handlers()} />);
  inStatus(await screen.findByText(QUIT_LINE));

  cleanup();
  render(<Line row={listedRow("fake-sid-9")} canResume {...handlers()} />);
  await flush();
  expect(screen.queryByText(QUIT_LINE)).toBeNull();
});

test("a_crash_record_says_so", async () => {
  const { Line } = await loadLine([record({ quit: false })]);
  render(<Line row={listedRow()} canResume {...handlers()} />);
  inStatus(await screen.findByText(CRASH_LINE));
  expect(screen.queryByText(QUIT_LINE)).toBeNull();
  expect(dismiss()).toBeInTheDocument();
});

test("resume_and_continue_fills_and_never_sends", async () => {
  const { Line } = await loadLine([record()]);
  const h = handlers();
  render(<Line row={listedRow()} canResume {...h} />);
  await screen.findByText(QUIT_LINE);
  fireEvent.click(resumeAndContinue());
  expect(h.onResumeAndFill).toHaveBeenCalledTimes(1);
  expect(h.onResumeAndFill).toHaveBeenCalledWith(FILL);
  expect(h.onResume).not.toHaveBeenCalled();
  await waitFor(() =>
    expect(mocks.interruptedDismiss).toHaveBeenCalledWith("fake-agent", FOLDER, "fake-sid-1"),
  );
  await flush();
  for (const send of ["agentPrompt", "agentStart", "agentRespond"]) {
    expect(mocks[send], send).not.toHaveBeenCalled();
  }
});

test("dismiss_removes_line_and_mark", async () => {
  const { Line, Mark } = await loadLine([record(), record({ agentSessionId: "fake-sid-2" })]);
  const h = handlers();
  render(
    <>
      <Line row={listedRow()} canResume {...h} />
      <Mark agentId="fake-agent" folder={FOLDER} agentSessionId="fake-sid-1" id="fake-mark-1" />
      <Mark agentId="fake-agent" folder={FOLDER} agentSessionId="fake-sid-2" id="fake-mark-2" />
    </>,
  );
  await screen.findByText(QUIT_LINE);
  await waitFor(() =>
    expect(document.getElementById("fake-mark-1")).toHaveTextContent("Interrupted"),
  );
  expect(document.getElementById("fake-mark-2")).toHaveTextContent("Interrupted");

  fireEvent.click(dismiss());
  expect(mocks.interruptedDismiss).toHaveBeenCalledTimes(1);
  expect(mocks.interruptedDismiss).toHaveBeenCalledWith("fake-agent", FOLDER, "fake-sid-1");
  expect(h.onResume).not.toHaveBeenCalled();
  expect(h.onResumeAndFill).not.toHaveBeenCalled();
  await waitFor(() => expect(screen.queryByText(QUIT_LINE)).toBeNull());
  await waitFor(() =>
    expect(document.getElementById("fake-mark-1")?.textContent ?? "").not.toMatch(/Interrupted/),
  );
  expect(document.getElementById("fake-mark-2")).toHaveTextContent("Interrupted");
});

test("no_resume_is_aria_disabled_with_a_reason", async () => {
  const { Line } = await loadLine([record()]);
  const h = handlers();
  render(<Line row={listedRow()} canResume={false} {...h} />);
  await screen.findByText(QUIT_LINE);
  for (const button of [resume(), resumeAndContinue()]) {
    expect(button).toHaveAttribute("aria-disabled", "true");
    expect(button).toHaveAccessibleDescription(new RegExp(NO_RESUME));
    fireEvent.click(button);
  }
  expect(h.onResume).not.toHaveBeenCalled();
  expect(h.onResumeAndFill).not.toHaveBeenCalled();
  expect(mocks.interruptedDismiss).not.toHaveBeenCalled();
  expect(dismiss()).not.toHaveAttribute("aria-disabled", "true");
});

test("a_deleted_connection_disables_resume", async () => {
  const { Line } = await loadLine([
    record({ profileId: "fake-conn-gone" }),
    record({ agentSessionId: "fake-sid-2", profileId: "fake-conn" }),
  ]);
  mocks.profilesList.mockResolvedValue([
    { id: "inherit", name: "Use my settings" },
    { id: "fake-conn", name: "Fake connection" },
  ]);
  const gone = handlers();
  render(<Line row={listedRow("fake-sid-1", { connection: "fake-conn" })} canResume {...gone} />);
  await screen.findByText(QUIT_LINE);
  for (const name of ["Resume", "Resume and continue"]) {
    const button = screen.getByRole("button", { name });
    await waitFor(() => expect(button).toHaveAttribute("aria-disabled", "true"));
    expect(button).toHaveAccessibleDescription(new RegExp(DELETED));
    fireEvent.click(button);
  }
  expect(gone.onResume).not.toHaveBeenCalled();
  expect(gone.onResumeAndFill).not.toHaveBeenCalled();

  cleanup();
  const kept = handlers();
  render(<Line row={listedRow("fake-sid-2")} canResume {...kept} />);
  await screen.findByText(QUIT_LINE);
  await flush();
  expect(resume()).not.toHaveAttribute("aria-disabled", "true");
  fireEvent.click(resume());
  expect(kept.onResume).toHaveBeenCalledTimes(1);
});

test("the_list_is_asked_once_per_window", async () => {
  const { Line, Mark } = await loadLine([record(), record({ agentSessionId: "fake-sid-2" })]);
  render(
    <>
      <Line row={listedRow("fake-sid-1")} canResume {...handlers()} />
      <Line row={listedRow("fake-sid-2")} canResume {...handlers()} />
      <Mark agentId="fake-agent" folder={FOLDER} agentSessionId="fake-sid-1" id="fake-mark-1" />
    </>,
  );
  await waitFor(() => expect(screen.getAllByText(QUIT_LINE)).toHaveLength(2));
  cleanup();
  render(<Line row={listedRow("fake-sid-2")} canResume {...handlers()} />);
  await screen.findByText(QUIT_LINE);
  await flush();
  expect(mocks.interruptedList).toHaveBeenCalledTimes(1);
});
