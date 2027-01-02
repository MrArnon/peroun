import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { install13 } from "../interfaces-13/helpers";
import {
  ENDING_SOON,
  has,
  MISSING,
  nodePanel,
  OK,
  type Status,
  TOO_OLD,
} from "../p13-node/helpers";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("../../src/ui/platform", () => ({ osName: () => "mac" }));
vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

vi.setConfig({ testTimeout: 20_000 });

const EVENT = "peroun-node-status";
const NEEDED = "Node.js is needed";
const TOO_OLD_LINE = "Node.js 22 or later is needed";

const answers = { current: MISSING as Status, recheck: MISSING as Status };
let seen: unknown[] = [];
const onEvent = (e: Event) => seen.push((e as CustomEvent).detail);

beforeEach(async () => {
  vi.resetModules();
  await import("../../src/api");
  resetApi();
  install13("missing");
  answers.current = MISSING;
  answers.recheck = MISSING;
  mocks.nodeStatus = vi.fn((recheck: boolean) =>
    Promise.resolve(recheck ? answers.recheck : answers.current),
  );
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  Element.prototype.scrollIntoView = vi.fn();
  seen = [];
  window.addEventListener(EVENT, onEvent);
});

afterEach(() => {
  window.removeEventListener(EVENT, onEvent);
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const renderApp = async () => {
  const { default: App } = (await import("../../src/App")) as { default: ComponentType };
  return render(<App />);
};

const startShowing = async (start: HTMLElement, line: string) =>
  waitFor(() => expect(within(start).getByText(has(line))).toBeInTheDocument());

const falseAsks = () => mocks.nodeStatus.mock.calls.filter(([recheck]) => recheck === false).length;

// Settings' own panel, in a tree of its own, answers "Check again" with `next`.
const checkInSettings = async (next: Status) => {
  const NodePanel = await nodePanel();
  const settings = render(<NodePanel where="settings" status={MISSING} />);
  answers.recheck = next;
  answers.current = next;
  act(() => {
    fireEvent.click(within(settings.container).getByRole("button", { name: "Check again" }));
  });
  await waitFor(() => expect(mocks.nodeStatus).toHaveBeenCalledWith(true));
  await waitFor(() => expect(seen).toContainEqual(next));
  return settings;
};

test("a_check_again_answer_reaches_the_start_area", async () => {
  const app = await renderApp();
  await startShowing(app.container, NEEDED);

  await checkInSettings(TOO_OLD);
  expect(seen.at(-1)).toEqual(TOO_OLD);

  await startShowing(app.container, TOO_OLD_LINE);
  expect(within(app.container).queryByText(has(NEEDED))).toBeNull();
  expect(
    within(app.container).getByText(has("Found: 20.11.1 at /fake/bin/node")),
  ).toBeInTheDocument();
});

test("a_later_mount_asks_again", async () => {
  const app = await renderApp();
  await startShowing(app.container, NEEDED);
  const before = falseAsks();
  expect(before).toBeGreaterThan(0);

  await checkInSettings(TOO_OLD);
  await startShowing(app.container, TOO_OLD_LINE);
  app.unmount();

  const again = await renderApp();
  await waitFor(() =>
    expect(falseAsks(), "the next mount asks nodeStatus(false)").toBeGreaterThan(before),
  );
  await startShowing(again.container, TOO_OLD_LINE);
  expect(within(again.container).queryByText(has(NEEDED))).toBeNull();
});

test("a_fixed_node_hides_the_start_line", async () => {
  for (const fixed of [OK, ENDING_SOON]) {
    cleanup();
    vi.resetModules();
    await import("../../src/api");
    answers.current = MISSING;
    answers.recheck = MISSING;
    seen = [];
    const app = await renderApp();
    await startShowing(app.container, NEEDED);

    await checkInSettings(fixed);
    await waitFor(() =>
      expect(within(app.container).queryByText(has(NEEDED)), fixed.state).toBeNull(),
    );
    expect(
      within(app.container).queryByRole("button", { name: "Check again" }),
      fixed.state,
    ).toBeNull();
    expect(within(app.container).queryByText(has("Found:")), fixed.state).toBeNull();
  }
});
