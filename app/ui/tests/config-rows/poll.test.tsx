import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { overview } from "../config-view/fixtures";
import { configMocks, resetConfigApi } from "../config-view/mocks";
import { renderView, waitRead } from "../config-view/render";
import { resetApi } from "../workspace/helpers";
import { setUpRows } from "./fixtures";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/config/configApi", async () =>
  (await import("../config-view/mocks")).createConfigApiMock(),
);

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  resetApi();
  resetConfigApi();
  setUpRows();
  localStorage.clear();
  configMocks.configOverview.mockImplementation((folder: string | null) =>
    Promise.resolve(overview({ folder })),
  );
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const advance = (ms: number) =>
  act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });

const asked = () => configMocks.configPluginItems.mock.calls.length;

test("plugin_items_ask_on_open_and_refresh_only", async () => {
  await renderView();
  await waitRead();
  await waitFor(() => expect(asked()).toBe(1));
  expect(configMocks.configPluginItems).toHaveBeenLastCalledWith(null);

  await advance(20_000);
  await waitFor(() => expect(configMocks.configStamps.mock.calls.length).toBeGreaterThanOrEqual(3));
  expect(configMocks.configOverview).toHaveBeenCalledTimes(1);
  expect(asked()).toBe(1);

  configMocks.configStamps.mockResolvedValue("fake-stamp-2");
  await advance(5_000);
  await waitFor(() => expect(configMocks.configOverview).toHaveBeenCalledTimes(2));
  await advance(10_000);
  expect(asked()).toBe(1);

  const selector = screen.getByRole("combobox", { name: "Folder" }) as HTMLSelectElement;
  const beta = within(selector).getByRole("option", { name: "beta-work" }) as HTMLOptionElement;
  fireEvent.change(selector, { target: { value: beta.value } });
  await waitFor(() => expect(asked()).toBe(2));
  expect(configMocks.configPluginItems).toHaveBeenLastCalledWith("/fake/beta-work");

  await advance(20_000);
  expect(asked()).toBe(2);

  fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
  await waitFor(() => expect(asked()).toBe(3));
  expect(configMocks.configPluginItems).toHaveBeenLastCalledWith("/fake/beta-work");
  await advance(20_000);
  expect(asked()).toBe(3);
});
