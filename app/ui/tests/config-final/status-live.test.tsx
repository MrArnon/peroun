import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ConfigOverview } from "../../src/config/types";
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

test("the live status carries asked refreshes and errors, not every re-read", async () => {
  configMocks.configOverview.mockResolvedValue(overview());
  await renderView();
  await waitRead();
  const live = screen.getByRole("status");
  expect(screen.getByText("Read just now")).toBeInTheDocument();
  expect(live).toHaveTextContent(/^$/);

  const next = deferred<ConfigOverview>();
  configMocks.configOverview.mockReturnValueOnce(next.promise);
  fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
  await waitFor(() => expect(live).toHaveTextContent("Reading…"));
  next.resolve(overview());
  await waitFor(() => expect(live).toHaveTextContent("Read just now"));

  configMocks.configOverview.mockRejectedValueOnce(new Error("Fake read failure"));
  fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
  await waitFor(() => expect(live).toHaveTextContent("Fake read failure"));
});
