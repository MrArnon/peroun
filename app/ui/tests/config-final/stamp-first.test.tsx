import { cleanup } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { overview } from "../config-view/fixtures";
import { configMocks, deferred, resetConfigApi } from "../config-view/mocks";
import { renderView, waitRead } from "../config-view/render";
import { resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/config/configApi", async () =>
  (await import("../config-view/mocks")).createConfigApiMock(),
);

beforeEach(() => {
  resetApi();
  resetConfigApi();
  localStorage.clear();
});
afterEach(cleanup);

test("a read takes the stamp before it reads the overview", async () => {
  const stamp = deferred<string>();
  configMocks.configStamps.mockReturnValueOnce(stamp.promise);
  configMocks.configOverview.mockResolvedValue(overview());
  await renderView();
  await new Promise((r) => setTimeout(r, 20));
  expect(configMocks.configStamps).toHaveBeenCalledTimes(1);
  expect(configMocks.configOverview).not.toHaveBeenCalled();
  stamp.resolve("fake-stamp-1");
  await waitRead();
});
