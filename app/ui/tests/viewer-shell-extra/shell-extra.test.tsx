import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { FileStamp, ViewerFile } from "../../src/api";
import * as api from "../../src/api";
import { VIEWS } from "../../src/viewer/kinds";
import ViewerView from "../../src/viewer/ViewerView";
import * as viewerApi from "../../src/viewer/viewerApi";
import { fakeFile, flush, installViews, settle, stampOf, tabProps } from "../viewer-shell/helpers";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/viewer/kinds", () => ({ VIEWS: {} }));

beforeEach(() => {
  vi.useFakeTimers();
  installViews(VIEWS);
  vi.mocked(api.viewerOpen).mockReset().mockResolvedValue(fakeFile());
  vi.mocked(api.viewerClose).mockReset().mockResolvedValue(undefined);
  vi.mocked(api.viewerOpenDefault).mockReset().mockResolvedValue(undefined);
  vi.mocked(viewerApi.viewerStat).mockReset().mockResolvedValue(stampOf(fakeFile()));
  vi.mocked(viewerApi.viewerReveal).mockReset().mockResolvedValue(undefined);
  vi.mocked(viewerApi.viewerQuickLook).mockReset().mockResolvedValue(undefined);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

async function openWith(file: ViewerFile = fakeFile()) {
  vi.mocked(api.viewerOpen).mockResolvedValue(file);
  const result = render(<ViewerView {...tabProps({ path: file.path })} />);
  await settle();
  return result;
}

test("toolbar_buttons_rove_with_arrow_keys", async () => {
  await openWith();
  const bar = screen.getByRole("toolbar", { name: "beta.ts" });
  const buttons = within(bar).getAllByRole("button");
  expect(buttons.map((b) => b.tabIndex)).toEqual([0, -1, -1, -1]);

  buttons[0].focus();
  fireEvent.keyDown(buttons[0], { key: "ArrowRight" });
  expect(document.activeElement).toBe(buttons[1]);
  expect(buttons.map((b) => b.tabIndex)).toEqual([-1, 0, -1, -1]);

  fireEvent.keyDown(buttons[1], { key: "End" });
  expect(document.activeElement).toBe(buttons[3]);
  fireEvent.keyDown(buttons[3], { key: "ArrowRight" });
  expect(document.activeElement).toBe(buttons[0]);
  fireEvent.keyDown(buttons[0], { key: "ArrowLeft" });
  expect(document.activeElement).toBe(buttons[3]);
  fireEvent.keyDown(buttons[3], { key: "Home" });
  expect(document.activeElement).toBe(buttons[0]);
});

test("toolbar_keeps_one_tab_stop_when_quick_preview_goes", async () => {
  const { rerender } = await openWith();
  const bar = () => screen.getByRole("toolbar", { name: "beta.ts" });
  const last = within(bar()).getByRole("button", { name: "Reload" });
  act(() => last.focus());
  expect(last.tabIndex).toBe(0);

  vi.mocked(api.viewerOpen).mockResolvedValue(fakeFile({ quickLook: false, path: "/r/b2.ts" }));
  rerender(<ViewerView {...tabProps({ path: "/r/b2.ts" })} />);
  await settle();
  const stops = within(bar())
    .getAllByRole("button")
    .filter((b) => b.tabIndex === 0);
  expect(stops).toHaveLength(1);
});

test("quick_preview_key_needs_only_command_and_y", async () => {
  await openWith();
  const reload = screen.getByRole("button", { name: "Reload" });
  reload.focus();
  fireEvent.keyDown(reload, { key: "Y", code: "KeyY", metaKey: true, shiftKey: true });
  fireEvent.keyDown(reload, { key: "y", code: "KeyY", metaKey: true, altKey: true });
  fireEvent.keyDown(reload, { key: "y", code: "KeyY", metaKey: true, ctrlKey: true });
  fireEvent.keyDown(reload, { key: "z", code: "KeyY", metaKey: true });
  await settle();
  expect(viewerApi.viewerQuickLook).not.toHaveBeenCalled();

  fireEvent.keyDown(reload, { key: "y", code: "KeyT", metaKey: true });
  await settle();
  expect(viewerApi.viewerQuickLook).toHaveBeenCalledTimes(1);
});

test("the_view_takes_focus_for_its_key", async () => {
  await openWith();
  const view = screen.getByRole("toolbar", { name: "beta.ts" }).closest("section");
  if (!view) throw new Error("no view section");
  expect(view.tabIndex).toBe(-1);
  view.focus();
  fireEvent.keyDown(view, { key: "y", code: "KeyY", metaKey: true });
  await settle();
  expect(viewerApi.viewerQuickLook).toHaveBeenCalledWith("v-fake-1");
});

test("default_app_failure_is_announced", async () => {
  vi.mocked(api.viewerOpenDefault).mockRejectedValue(new Error("No app opens this file"));
  await openWith(fakeFile({ kind: "other" }));
  const body = screen.getByText("This file is not shown here").closest(".viewer-body");
  if (!(body instanceof HTMLElement)) throw new Error("no body");
  fireEvent.click(within(body).getByRole("button", { name: "Open in default app" }));
  await settle();
  const line = within(body)
    .getAllByRole("status")
    .find((s) => s.textContent === "No app opens this file");
  expect(line).toBeDefined();
});

test("opening_and_refusal_lines_sit_in_the_view", async () => {
  vi.mocked(api.viewerOpen).mockReturnValue(new Promise<ViewerFile>(() => {}));
  const { unmount } = render(<ViewerView {...tabProps()} />);
  expect(screen.getByText("Opening…").closest("section.viewer")).not.toBeNull();
  unmount();

  vi.mocked(api.viewerOpen).mockRejectedValue(new Error("The file could not be read"));
  render(<ViewerView {...tabProps()} />);
  await settle();
  expect(screen.getByText("The file could not be read").closest("section.viewer")).not.toBeNull();
});

test("one_stat_at_a_time_across_hide_and_show", async () => {
  let answer: (stamp: FileStamp | null) => void = () => {};
  vi.mocked(viewerApi.viewerStat).mockImplementation(
    () =>
      new Promise<FileStamp | null>((resolve) => {
        answer = resolve;
      }),
  );
  const props = tabProps();
  const { rerender } = render(<ViewerView {...props} />);
  await settle();
  expect(viewerApi.viewerStat).toHaveBeenCalledTimes(1);

  rerender(<ViewerView {...props} visible={false} />);
  rerender(<ViewerView {...props} visible={true} />);
  await settle();
  expect(viewerApi.viewerStat).toHaveBeenCalledTimes(1);

  await act(async () => answer(null));
  await settle();
  expect(screen.getByText("The file was moved or deleted")).toBeInTheDocument();
  await flush(2_000);
  expect(viewerApi.viewerStat).toHaveBeenCalledTimes(2);
});
