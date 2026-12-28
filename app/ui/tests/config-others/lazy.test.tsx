import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { configMocks, resetConfigApi } from "../config-view/mocks";
import { openTab, renderView, waitRead } from "../config-view/render";
import { resetApi } from "../workspace/helpers";
import { openOthers, setUpOthers } from "./fixtures";

// Alone in its file: a mocked module is evaluated once per file.
const h = vi.hoisted(() => ({ tab: 0 }));

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/config/configApi", async () =>
  (await import("../config-view/mocks")).createConfigApiMock(),
);
vi.mock("../../src/config/OtherAgentsTab", async (importOriginal) => {
  h.tab += 1;
  return await importOriginal();
});

beforeEach(() => {
  resetApi();
  resetConfigApi();
  setUpOthers();
  localStorage.clear();
});
afterEach(cleanup);

test("other_agents_tab_is_lazy", async () => {
  await renderView();
  await waitRead();
  await openTab("Files");
  await openTab("Hooks");
  fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
  await waitRead(2);
  expect(h.tab).toBe(0);
  expect(configMocks.configOtherAgents).not.toHaveBeenCalled();
  expect(configMocks.configOtherText).not.toHaveBeenCalled();

  await openOthers();
  await waitFor(() => expect(h.tab).toBe(1));
  await waitFor(() => expect(configMocks.configOtherAgents).toHaveBeenCalledTimes(1));
  expect((await screen.findAllByText(/Fake user settings/)).length).toBeGreaterThan(0);

  await openTab("Settings");
  await openOthers();
  expect(h.tab).toBe(1);
});
