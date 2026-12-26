import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import { VIEWS } from "../../src/viewer/kinds";
import { STAMP_EVERY_MS } from "../../src/viewer/useStamp";
import ViewerView from "../../src/viewer/ViewerView";
import * as viewerApi from "../../src/viewer/viewerApi";
import { fakeFile, flush, installViews, lastProps, settle, stampOf, tabProps } from "./helpers";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/viewer/kinds", () => ({ VIEWS: {} }));
vi.mock("../../src/viewer/tokens/languages", async (importOriginal) => ({
  ...(await importOriginal<object>()),
  languageFor: vi.fn((hint: string | null) => (hint === "ts" ? "typescript" : null)),
  languageName: vi.fn((language: string | null) =>
    language === "typescript" ? "TypeScript" : null,
  ),
}));

const stat = () => vi.mocked(viewerApi.viewerStat);

beforeEach(() => {
  vi.useFakeTimers();
  installViews(VIEWS);
  vi.mocked(api.viewerOpen).mockReset().mockResolvedValue(fakeFile());
  vi.mocked(api.viewerClose).mockReset().mockResolvedValue(undefined);
  stat().mockReset().mockResolvedValue(stampOf(fakeFile()));
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

async function untilCalls(count: number) {
  for (let i = 0; i < 40 && stat().mock.calls.length < count; i++) await flush(250);
  await settle();
  expect(stat().mock.calls.length).toBe(count);
}

test("stamp_change_reloads", async () => {
  expect(STAMP_EVERY_MS).toBe(2000);
  const newer = { bytes: 12_400, modifiedMs: 1_700_000_005_000 };
  stat().mockReset().mockResolvedValueOnce(stampOf(fakeFile())).mockResolvedValue(newer);
  render(<ViewerView {...tabProps()} />);
  await settle();
  const before = lastProps().reloadKey;

  await untilCalls(1);
  expect(lastProps().reloadKey).toBe(before);
  expect(stat()).toHaveBeenCalledWith("v-fake-1");

  await untilCalls(2);
  expect(lastProps().reloadKey).toBe(before + 1);

  await flush(STAMP_EVERY_MS * 2 + 100);
  await settle();
  expect(stat().mock.calls.length).toBeGreaterThanOrEqual(4);
  expect(lastProps().reloadKey).toBe(before + 1);
});

test("epoch_change_reloads", async () => {
  const props = tabProps();
  const { rerender } = render(<ViewerView {...props} />);
  await settle();
  const first = lastProps().reloadKey;

  rerender(<ViewerView {...props} epoch={1} />);
  await settle();
  const second = lastProps().reloadKey;
  expect(second).toBeGreaterThan(first);

  const bar = screen.getByRole("toolbar", { name: "beta.ts" });
  fireEvent.click(within(bar).getByRole("button", { name: "Reload" }));
  await settle();
  expect(lastProps().reloadKey).toBeGreaterThan(second);
});

test("gone_file_says_so", async () => {
  stat().mockResolvedValue(null);
  render(<ViewerView {...tabProps()} />);
  await settle();
  await untilCalls(1);
  expect(screen.getByText("The file was moved or deleted")).toBeInTheDocument();
  expect(screen.getAllByRole("button", { name: "Reload" }).length).toBeGreaterThan(0);
});

test("polling_stops_when_hidden", async () => {
  const props = tabProps({ visible: false });
  const { rerender } = render(<ViewerView {...props} />);
  await settle();
  await flush(10_000);
  await settle();
  expect(stat()).not.toHaveBeenCalled();

  rerender(<ViewerView {...props} visible={true} />);
  await settle();
  expect(stat()).toHaveBeenCalledTimes(1);
  expect(stat()).toHaveBeenCalledWith("v-fake-1");
  await flush(1_500);
  expect(stat()).toHaveBeenCalledTimes(1);
});

test("closes_the_id_on_unmount", async () => {
  vi.mocked(api.viewerOpen).mockImplementation(async (path: string) =>
    path === "/r/src/gamma.ts"
      ? fakeFile({ id: "v-fake-2", path, name: "gamma.ts", relative: "src/gamma.ts" })
      : fakeFile(),
  );
  const props = tabProps();
  const { rerender, unmount } = render(<ViewerView {...props} />);
  await settle();
  expect(api.viewerClose).not.toHaveBeenCalled();

  rerender(<ViewerView {...props} path="/r/src/gamma.ts" />);
  await settle();
  const open = vi.mocked(api.viewerOpen).mock;
  const close = vi.mocked(api.viewerClose).mock;
  expect(open.calls.map((c) => c[0])).toEqual(["/r/src/beta.ts", "/r/src/gamma.ts"]);
  expect(close.calls).toEqual([["v-fake-1"]]);
  expect(close.invocationCallOrder[0]).toBeLessThan(open.invocationCallOrder[1]);

  unmount();
  expect(close.calls).toEqual([["v-fake-1"], ["v-fake-2"]]);
  const polls = stat().mock.calls.length;
  await flush(10_000);
  expect(stat().mock.calls.length).toBe(polls);
});
