import { cleanup, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { overview } from "../config-view/fixtures";
import { configMocks, resetConfigApi } from "../config-view/mocks";
import { openTab, renderView, waitRead } from "../config-view/render";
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

test("folders with the same last segment read apart", async () => {
  configMocks.configOverview.mockResolvedValue(overview({ folder: null }));
  await renderView({
    folders: [
      { path: "/fake/a/app", label: "app" },
      { path: "/fake/b/app", label: "app" },
      { path: "/fake/c/other", label: "other" },
    ],
  });
  await waitRead();
  const options = within(screen.getByRole("combobox", { name: "Folder" }))
    .getAllByRole("option")
    .map((o) => o.textContent);
  expect(options).toEqual(["Everywhere", "a/app", "b/app", "other"]);
});

test("Everywhere offers no new memory file", async () => {
  configMocks.configOverview.mockResolvedValue(overview({ folder: null }));
  await renderView();
  await waitRead();
  const panel = await openTab("Files");
  expect(within(panel).queryByRole("button", { name: "New memory file" })).toBeNull();
  expect(within(panel).getByRole("button", { name: "New agent" })).toBeInTheDocument();
  cleanup();

  configMocks.configOverview.mockResolvedValue(overview());
  await renderView();
  await waitRead(2);
  const shown = await openTab("Files");
  expect(within(shown).getByRole("button", { name: "New memory file" })).toBeInTheDocument();
});
