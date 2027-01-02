import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { SessionRow } from "../../src/api";
import {
  FILL,
  FOLDER,
  flush,
  listedRow,
  loadLine,
  QUIT_LINE,
  record,
} from "../p13-interrupted/helpers";
import { deferred } from "../p13-node/helpers";
import { installMatchMedia } from "../theme/harness";
import { mocks } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

type Props = {
  row: SessionRow;
  canResume: boolean;
  onResume: () => unknown;
  onResumeAndFill: (text: string) => unknown;
};

const REFUSED = "Fake start was refused";
const REFUSED_AGAIN = "Fake fill start was refused";

beforeEach(() => {
  localStorage.clear();
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const load = async (sids: string[]) => {
  const { Line } = await loadLine(sids.map((sid) => record({ agentSessionId: sid })));
  return Line as unknown as (p: Props) => ReactElement;
};

const lineOf = async (sid: string) => {
  const region = await waitFor(() => {
    const el = document.querySelector<HTMLElement>(`[data-fake-line="${sid}"]`);
    expect(el).not.toBeNull();
    expect(within(el as HTMLElement).getByText(QUIT_LINE)).toBeInTheDocument();
    return el as HTMLElement;
  });
  return region;
};

const button = (root: HTMLElement, name: string) => within(root).getByRole("button", { name });

const usable = (el: HTMLElement) => {
  expect(el).toBeEnabled();
  expect(el).not.toHaveAttribute("aria-disabled", "true");
};

// A browser drops the focus from a button that turns disabled; jsdom keeps it.
const press = (el: HTMLElement) => {
  el.focus();
  act(() => {
    fireEvent.click(el);
  });
  if ((el as HTMLButtonElement).disabled) act(() => el.blur());
};

const dismissedFor = (sid: string) =>
  mocks.interruptedDismiss.mock.calls.filter((call) => call[2] === sid).length;

test("the_record_stays_until_the_resume_starts", async () => {
  const Line = await load(["fake-sid-1", "fake-sid-2"]);
  const resume = deferred<unknown>();
  const fill = deferred<unknown>();
  const onResume = vi.fn(() => resume.promise);
  const onResumeAndFill = vi.fn((_text: string) => fill.promise);
  render(
    <>
      <div data-fake-line="fake-sid-1">
        <Line
          row={listedRow("fake-sid-1")}
          canResume
          onResume={onResume}
          onResumeAndFill={vi.fn()}
        />
      </div>
      <div data-fake-line="fake-sid-2">
        <Line
          row={listedRow("fake-sid-2")}
          canResume
          onResume={vi.fn()}
          onResumeAndFill={onResumeAndFill}
        />
      </div>
    </>,
  );
  const first = await lineOf("fake-sid-1");
  const second = await lineOf("fake-sid-2");

  press(button(first, "Resume"));
  press(button(second, "Resume and continue"));
  expect(onResume).toHaveBeenCalledTimes(1);
  expect(onResumeAndFill).toHaveBeenCalledWith(FILL);
  await flush();
  expect(
    mocks.interruptedDismiss,
    "nothing dismissed before the starts answer",
  ).not.toHaveBeenCalled();
  expect(within(first).getByText(QUIT_LINE)).toBeInTheDocument();
  expect(within(second).getByText(QUIT_LINE)).toBeInTheDocument();

  await act(async () => {
    resume.resolve("fake-key-1");
    await resume.promise;
  });
  await waitFor(() =>
    expect(mocks.interruptedDismiss).toHaveBeenCalledWith("fake-agent", FOLDER, "fake-sid-1"),
  );
  await waitFor(() => expect(within(first).queryByText(QUIT_LINE)).toBeNull());
  expect(dismissedFor("fake-sid-2")).toBe(0);
  expect(within(second).getByText(QUIT_LINE)).toBeInTheDocument();

  await act(async () => {
    fill.resolve("fake-key-2");
    await fill.promise;
  });
  await waitFor(() =>
    expect(mocks.interruptedDismiss).toHaveBeenCalledWith("fake-agent", FOLDER, "fake-sid-2"),
  );
  await waitFor(() => expect(within(second).queryByText(QUIT_LINE)).toBeNull());
  expect(mocks.interruptedDismiss).toHaveBeenCalledTimes(2);
});

test("a_refused_resume_keeps_the_line_with_its_error", async () => {
  const Line = await load(["fake-sid-1"]);
  const onResume = vi
    .fn<() => Promise<unknown>>()
    .mockRejectedValueOnce(new Error(REFUSED))
    .mockResolvedValueOnce("fake-key-1");
  const onResumeAndFill = vi
    .fn<(text: string) => Promise<unknown>>()
    .mockRejectedValueOnce(new Error(REFUSED_AGAIN));
  render(
    <div data-fake-line="fake-sid-1">
      <Line
        row={listedRow("fake-sid-1")}
        canResume
        onResume={onResume}
        onResumeAndFill={onResumeAndFill}
      />
    </div>,
  );
  const line = await lineOf("fake-sid-1");

  const resume = button(line, "Resume");
  press(resume);
  const error = await within(line).findByText(new RegExp(REFUSED));
  expect(
    within(line).getByText(QUIT_LINE).compareDocumentPosition(error) &
      Node.DOCUMENT_POSITION_FOLLOWING,
    "the error sits under the line",
  ).toBeTruthy();
  await flush();
  expect(mocks.interruptedDismiss).not.toHaveBeenCalled();
  expect(within(line).getByText(QUIT_LINE)).toBeInTheDocument();
  const again = button(line, "Resume");
  await waitFor(() => usable(again));
  await waitFor(() => expect(again).toHaveFocus());
  usable(button(line, "Resume and continue"));
  usable(button(line, "Dismiss"));

  const fill = button(line, "Resume and continue");
  press(fill);
  expect(onResumeAndFill).toHaveBeenCalledWith(FILL);
  await within(line).findByText(new RegExp(REFUSED_AGAIN));
  await flush();
  expect(mocks.interruptedDismiss).not.toHaveBeenCalled();
  const fillAgain = button(line, "Resume and continue");
  await waitFor(() => usable(fillAgain));
  await waitFor(() => expect(fillAgain).toHaveFocus());

  press(button(line, "Resume"));
  expect(onResume).toHaveBeenCalledTimes(2);
  await waitFor(() =>
    expect(mocks.interruptedDismiss).toHaveBeenCalledWith("fake-agent", FOLDER, "fake-sid-1"),
  );
  await waitFor(() => expect(within(line).queryByText(QUIT_LINE)).toBeNull());
  expect(screen.queryByText(new RegExp(REFUSED))).toBeNull();
});

test("a_void_handler_dismisses_as_before", async () => {
  const Line = await load(["fake-sid-1", "fake-sid-2"]);
  const onResume = vi.fn(() => undefined);
  const onResumeAndFill = vi.fn((_text: string) => undefined);
  render(
    <>
      <div data-fake-line="fake-sid-1">
        <Line
          row={listedRow("fake-sid-1")}
          canResume
          onResume={onResume}
          onResumeAndFill={vi.fn()}
        />
      </div>
      <div data-fake-line="fake-sid-2">
        <Line
          row={listedRow("fake-sid-2")}
          canResume
          onResume={vi.fn()}
          onResumeAndFill={onResumeAndFill}
        />
      </div>
    </>,
  );
  const first = await lineOf("fake-sid-1");
  const second = await lineOf("fake-sid-2");

  press(button(first, "Resume"));
  expect(onResume).toHaveBeenCalledTimes(1);
  await waitFor(() =>
    expect(mocks.interruptedDismiss).toHaveBeenCalledWith("fake-agent", FOLDER, "fake-sid-1"),
  );
  await waitFor(() => expect(within(first).queryByText(QUIT_LINE)).toBeNull());

  press(button(second, "Resume and continue"));
  expect(onResumeAndFill).toHaveBeenCalledWith(FILL);
  await waitFor(() =>
    expect(mocks.interruptedDismiss).toHaveBeenCalledWith("fake-agent", FOLDER, "fake-sid-2"),
  );
  await waitFor(() => expect(within(second).queryByText(QUIT_LINE)).toBeNull());
  expect(mocks.interruptedDismiss).toHaveBeenCalledTimes(2);
});
