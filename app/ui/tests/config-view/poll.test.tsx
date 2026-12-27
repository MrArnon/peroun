import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ConfigOverview } from "../../src/config/types";
import { resetApi } from "../workspace/helpers";
import { overview } from "./fixtures";
import { configMocks, deferred, resetConfigApi } from "./mocks";
import { renderView, waitRead } from "./render";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/config/configApi", async () => (await import("./mocks")).createConfigApiMock());

let hidden = false;

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  resetApi();
  resetConfigApi();
  localStorage.clear();
  hidden = false;
  Object.defineProperty(document, "hidden", { configurable: true, get: () => hidden });
  Object.defineProperty(document, "visibilityState", {
    configurable: true,
    get: () => (hidden ? "hidden" : "visible"),
  });
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  delete (document as { hidden?: boolean }).hidden;
  delete (document as { visibilityState?: string }).visibilityState;
});

const advance = (ms: number) =>
  act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });

const setHidden = (value: boolean) =>
  act(() => {
    hidden = value;
    document.dispatchEvent(new Event("visibilitychange"));
  });

test("status_line_and_refresh", async () => {
  const first = deferred<ConfigOverview>();
  configMocks.configOverview.mockReturnValueOnce(first.promise);
  await renderView();
  expect(await screen.findByText("Reading…")).toBeInTheDocument();
  await act(async () => first.resolve(overview()));
  await waitFor(() => expect(screen.queryByText("Reading…")).not.toBeInTheDocument());

  await advance(150_000);
  expect(screen.getByText("Read 2 min ago")).toBeInTheDocument();
  expect(configMocks.configOverview).toHaveBeenCalledTimes(1);

  const second = deferred<ConfigOverview>();
  configMocks.configOverview.mockReturnValueOnce(second.promise);
  fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
  await waitFor(() => expect(configMocks.configOverview).toHaveBeenCalledTimes(2));
  expect(await screen.findByText("Reading…")).toBeInTheDocument();
  await act(async () => second.reject("fake: the overview failed"));
  expect(await screen.findByText(/fake: the overview failed/)).toBeInTheDocument();
  expect(screen.queryByText("Reading…")).not.toBeInTheDocument();

  fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
  await waitRead(3);
  expect(screen.queryByText(/fake: the overview failed/)).not.toBeInTheDocument();
});

test("stamp_poll_only_while_visible", async () => {
  const { update } = await renderView();
  await waitRead();
  await advance(15_000);
  await waitFor(() => expect(configMocks.configStamps.mock.calls.length).toBeGreaterThanOrEqual(3));
  expect(configMocks.configStamps).toHaveBeenCalledWith(null);
  expect(configMocks.configOverview).toHaveBeenCalledTimes(1);

  configMocks.configStamps.mockResolvedValue("fake-stamp-2");
  await advance(5_000);
  await waitFor(() => expect(configMocks.configOverview).toHaveBeenCalledTimes(2));
  await advance(15_000);
  expect(configMocks.configOverview).toHaveBeenCalledTimes(2);

  update({ visible: false });
  await advance(0);
  const whileElsewhere = configMocks.configStamps.mock.calls.length;
  await advance(20_000);
  expect(configMocks.configStamps).toHaveBeenCalledTimes(whileElsewhere);

  await setHidden(true);
  update({ visible: true });
  await advance(0);
  const whileHidden = configMocks.configStamps.mock.calls.length;
  await advance(20_000);
  expect(configMocks.configStamps).toHaveBeenCalledTimes(whileHidden);

  await setHidden(false);
  await advance(5_000);
  await waitFor(() =>
    expect(configMocks.configStamps.mock.calls.length).toBeGreaterThan(whileHidden),
  );
  expect(configMocks.configOverview).toHaveBeenCalledTimes(2);
});
