import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { resetApi } from "../workspace/helpers";
import { FILE_ITEMS, withItems } from "./files-fixture";
import { hook, overview } from "./fixtures";
import { configMocks, resetConfigApi } from "./mocks";
import { openTab, renderView, waitRead } from "./render";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/config/configApi", async () => (await import("./mocks")).createConfigApiMock());

beforeEach(() => {
  resetApi();
  resetConfigApi();
  localStorage.clear();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

test("a_failed_read_keeps_its_stamp", async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  await renderView();
  await waitRead();
  configMocks.configStamps.mockResolvedValue("fake-stamp-2");
  configMocks.configOverview.mockRejectedValue("fake: the overview failed");
  await act(async () => {
    await vi.advanceTimersByTimeAsync(5_000);
  });
  await waitFor(() => expect(configMocks.configOverview).toHaveBeenCalledTimes(2));
  expect(await screen.findByText(/fake: the overview failed/)).toBeInTheDocument();
  await act(async () => {
    await vi.advanceTimersByTimeAsync(20_000);
  });
  expect(configMocks.configOverview).toHaveBeenCalledTimes(2);
});

test("row_controls_name_their_row", async () => {
  configMocks.configOverview.mockResolvedValue({
    ...withItems(FILE_ITEMS),
    hooks: [
      hook("hook-1", "user", "PreToolUse", "fake-check"),
      hook("hook-2", "project", "PostToolUse", "fake-format", { matcher: "Edit" }),
    ],
  });
  await renderView();
  await waitRead();

  const hooks = await openTab("Hooks");
  expect(
    within(hooks).getByRole("button", { name: "Edit hook: User PreToolUse every" }),
  ).toBeTruthy();
  expect(
    within(hooks).getByRole("button", { name: "Remove hook: Project PostToolUse Edit" }),
  ).toBeTruthy();
  expect(
    within(hooks).getByRole("switch", { name: "Hook runs: User PreToolUse every" }),
  ).toBeTruthy();

  const files = await openTab("Files");
  expect(within(files).getByRole("button", { name: "Delete fake-reviewer, Project" })).toBeTruthy();
  expect(
    within(files).getByRole("button", { name: "Backups… of fake-reviewer, User" }),
  ).toBeTruthy();
});

test("the_tab_panel_takes_focus", async () => {
  configMocks.configOverview.mockResolvedValue(overview());
  await renderView();
  await waitRead();
  expect(screen.getByRole("tabpanel")).toHaveAttribute("tabindex", "0");
});
