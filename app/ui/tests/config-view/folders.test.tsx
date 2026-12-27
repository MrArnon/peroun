import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { resetApi } from "../workspace/helpers";
import { overview } from "./fixtures";
import { configMocks, resetConfigApi } from "./mocks";
import { FOLDERS, renderView, waitRead } from "./render";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/config/configApi", async () => (await import("./mocks")).createConfigApiMock());

beforeEach(() => {
  resetApi();
  resetConfigApi();
  localStorage.clear();
  configMocks.configOverview.mockImplementation((folder: string | null) =>
    Promise.resolve(overview({ folder })),
  );
});

afterEach(() => {
  cleanup();
});

const selector = () => screen.getByRole("combobox", { name: "Folder" }) as HTMLSelectElement;

test("folder_selector_lists_everywhere_and_known_folders", async () => {
  await renderView();
  await waitRead();
  expect(configMocks.configOverview).toHaveBeenLastCalledWith(null);

  const options = within(selector()).getAllByRole("option") as HTMLOptionElement[];
  expect(options.map((o) => o.textContent)).toEqual(["Everywhere", ...FOLDERS.map((f) => f.label)]);
  expect(options[0]?.selected).toBe(true);

  const beta = options.find((o) => o.textContent === "beta-work") as HTMLOptionElement;
  fireEvent.change(selector(), { target: { value: beta.value } });
  await waitRead(2);
  expect(configMocks.configOverview).toHaveBeenLastCalledWith("/fake/beta-work");
  cleanup();

  configMocks.configOverview.mockClear();
  await renderView();
  await waitRead(1);
  expect(configMocks.configOverview).toHaveBeenCalledWith("/fake/beta-work");
  expect(configMocks.configOverview).not.toHaveBeenCalledWith(null);
  const kept = within(selector()).getByRole("option", { name: "beta-work" }) as HTMLOptionElement;
  await waitFor(() => expect(kept.selected).toBe(true));
});
