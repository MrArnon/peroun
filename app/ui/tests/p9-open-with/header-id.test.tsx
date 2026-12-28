import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import { VIEWS } from "../../src/viewer/kinds";
import ViewerView from "../../src/viewer/ViewerView";
import * as viewerApi from "../../src/viewer/viewerApi";
import { fakeFile, installViews, settle, stampOf, tabProps } from "../viewer-shell/helpers";
import { CANCELLED, callOrder, OPEN_WITH, OPENED, onPlatform } from "./helpers";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/viewer/kinds", () => ({ VIEWS: {} }));

const pick = () => vi.mocked(api.openWithPick);
const TAB = fakeFile().id;
const FRESH = "v-fake-9";

beforeEach(() => {
  vi.useFakeTimers();
  onPlatform("mac");
  installViews(VIEWS);
  vi.mocked(api.viewerOpen).mockReset().mockResolvedValue(fakeFile());
  vi.mocked(api.viewerClose).mockReset().mockResolvedValue(undefined);
  pick().mockReset().mockResolvedValue(OPENED);
  vi.mocked(viewerApi.viewerStat).mockReset().mockResolvedValue(stampOf(fakeFile()));
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

test.each([
  ["opened", OPENED],
  ["cancelled", CANCELLED],
])("header_open_with_keeps_the_tab_id (%s)", async (_, outcome) => {
  pick().mockResolvedValue(outcome);
  render(<ViewerView {...tabProps({ path: fakeFile().path })} />);
  await settle();
  const bar = screen.getByRole("toolbar", { name: "beta.ts" });
  const before = vi.mocked(api.viewerOpen).mock.calls.length;
  vi.mocked(api.viewerOpen).mockResolvedValue(fakeFile({ id: FRESH }));

  fireEvent.click(within(bar).getByRole("button", { name: OPEN_WITH }));
  await settle();
  expect(vi.mocked(api.viewerOpen).mock.calls[before]).toEqual([fakeFile().path]);
  expect(pick()).toHaveBeenCalledTimes(1);
  expect(pick()).toHaveBeenCalledWith(FRESH);
  expect(api.viewerClose).toHaveBeenCalledTimes(1);
  expect(api.viewerClose).toHaveBeenCalledWith(FRESH);
  expect(api.viewerClose).not.toHaveBeenCalledWith(TAB);
  expect(callOrder(api.openWithPick)).toBeLessThan(callOrder(api.viewerClose));
});
