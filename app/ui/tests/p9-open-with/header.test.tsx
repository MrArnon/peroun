import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import { VIEWS } from "../../src/viewer/kinds";
import ViewerView from "../../src/viewer/ViewerView";
import * as viewerApi from "../../src/viewer/viewerApi";
import { fakeFile, flush, installViews, settle, stampOf, tabProps } from "../viewer-shell/helpers";
import { CANCELLED, OPEN_WITH, OPENED, onPlatform, type Platform } from "./helpers";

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

const pick = () => vi.mocked(api.openWithPick);

beforeEach(() => {
  vi.useFakeTimers();
  installViews(VIEWS);
  vi.mocked(api.viewerOpen).mockReset().mockResolvedValue(fakeFile());
  vi.mocked(api.viewerClose).mockReset().mockResolvedValue(undefined);
  vi.mocked(api.viewerOpenDefault).mockReset().mockResolvedValue(undefined);
  pick().mockReset().mockResolvedValue(OPENED);
  vi.mocked(viewerApi.viewerStat).mockReset().mockResolvedValue(stampOf(fakeFile()));
  vi.mocked(viewerApi.viewerReveal).mockReset().mockResolvedValue(undefined);
  vi.mocked(viewerApi.viewerQuickLook).mockReset().mockResolvedValue(undefined);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

const openHeader = async () => {
  render(<ViewerView {...tabProps({ path: fakeFile().path })} />);
  await settle();
  return screen.getByRole("toolbar", { name: "beta.ts" });
};

test.each<Platform>(["mac", "windows"])(
  "tree_and_header_offer_open_with (header, %s)",
  async (p) => {
    onPlatform(p);
    const bar = await openHeader();
    const buttons = within(bar).getAllByRole("button");
    const openWith = within(bar).getByRole("button", { name: OPEN_WITH });
    const byDefault = within(bar).getByRole("button", { name: "Open in default app" });
    expect(Math.abs(buttons.indexOf(openWith) - buttons.indexOf(byDefault))).toBe(1);

    fireEvent.click(openWith);
    await settle();
    expect(pick()).toHaveBeenCalledTimes(1);
    expect(pick()).toHaveBeenCalledWith("v-fake-1");
    expect(api.viewerOpenDefault).not.toHaveBeenCalled();
    expect(viewerApi.viewerReveal).not.toHaveBeenCalled();
  },
);

test("open_with_hidden_where_unsupported (header)", async () => {
  onPlatform("linux");
  const bar = await openHeader();
  expect(within(bar).getByRole("button", { name: "Open in default app" })).toBeInTheDocument();
  expect(within(bar).queryByRole("button", { name: OPEN_WITH })).not.toBeInTheDocument();
  expect(within(bar).queryAllByRole("button", { name: /open with/i })).toHaveLength(0);
});

test("cancelled_pick_opens_nothing (header)", async () => {
  onPlatform("windows");
  pick().mockResolvedValue(CANCELLED);
  const bar = await openHeader();
  const before = document.body.textContent;
  fireEvent.click(within(bar).getByRole("button", { name: OPEN_WITH }));
  await settle();
  await flush(1_000);
  expect(pick()).toHaveBeenCalledWith("v-fake-1");
  expect(document.body.textContent).toBe(before);
  expect(api.viewerOpenDefault).not.toHaveBeenCalled();
});
