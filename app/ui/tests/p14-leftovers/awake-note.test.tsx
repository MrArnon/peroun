import "@testing-library/jest-dom/vitest";
import { act, cleanup, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { renderSettings } from "../p12-settings/helpers";
import { installPowerMocks, NOT_HELD, type PowerView } from "../p13-awake/power";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("../../src/ui/platform", () => ({ osName: () => "linux" }));
vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
await import("../../src/api");

const KEEP = "Keep the computer awake while sessions work";
const NOTE = "Fake note: the hold could not start.";

const has = (text: string) => (_: string, el: Element | null) =>
  el !== null &&
  (el.textContent ?? "").includes(text) &&
  [...el.children].every((child) => !(child.textContent ?? "").includes(text));

const live = new Set<(view: PowerView) => void>();

// Called or awaited, the unlisten removes the listener it was handed for.
const listenWith = (first: PowerView) => {
  installPowerMocks(first);
  live.clear();
  mocks.onPowerState = vi.fn((cb: (view: PowerView) => void) => {
    live.add(cb);
    const off = () => {
      live.delete(cb);
    };
    return Object.assign(off, {
      // biome-ignore lint/suspicious/noThenProperty: it stands in for a promise on purpose.
      then: (resolve?: (fn: () => void) => unknown, reject?: (e: unknown) => unknown) =>
        Promise.resolve(off).then(resolve, reject),
    });
  });
};

const push = (view: PowerView) =>
  act(() => {
    for (const cb of [...live]) cb(view);
  });

beforeEach(() => {
  resetApi();
  listenWith(NOT_HELD);
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  Object.defineProperty(Element.prototype, "scrollIntoView", {
    configurable: true,
    writable: true,
    value: vi.fn(),
  });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const mounted = async () => {
  const view = await renderSettings();
  await screen.findByRole("checkbox", { name: KEEP });
  await waitFor(() => expect(live.size, "the rows follow power://state").toBeGreaterThan(0));
  await waitFor(() => expect(mocks.powerState).toHaveBeenCalled());
  return view;
};

test("a_later_note_shows_in_settings", async () => {
  await mounted();
  await act(async () => {
    await new Promise((r) => setTimeout(r, 30));
  });
  expect(screen.queryByText(has(NOTE))).toBeNull();

  push({ held: false, working: 1, note: NOTE });
  const note = await screen.findByText(has(NOTE));
  expect(note.closest('[role="status"]'), "announced as a status").not.toBeNull();
  const keep = screen.getByRole("checkbox", { name: KEEP });
  expect(
    keep.compareDocumentPosition(note) & Node.DOCUMENT_POSITION_FOLLOWING,
    "the note sits under the rows",
  ).toBeTruthy();
});

test("a_cleared_note_goes", async () => {
  listenWith({ held: false, working: 1, note: NOTE });
  await mounted();
  await screen.findByText(has(NOTE));

  push({ held: true, working: 1, note: null });
  await waitFor(() => expect(screen.queryByText(has(NOTE))).toBeNull());

  push({ held: false, working: 1, note: NOTE });
  const back = await screen.findByText(has(NOTE));
  expect(back.closest('[role="status"]')).not.toBeNull();
});

test("the_listener_is_removed_on_unmount", async () => {
  const view = await mounted();
  expect(mocks.onPowerState).toHaveBeenCalled();
  view.unmount();
  await act(async () => {
    await new Promise((r) => setTimeout(r, 30));
  });
  expect(live.size, "no power://state listener left").toBe(0);
  expect(() => push({ held: false, working: 1, note: NOTE })).not.toThrow();
  expect(screen.queryByText(has(NOTE))).toBeNull();
});
