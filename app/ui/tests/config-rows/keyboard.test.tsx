import { cleanup, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { item, overview } from "../config-view/fixtures";
import { configMocks, resetConfigApi } from "../config-view/mocks";
import { codeTexts, follows, openTab, renderView, rowWith, waitRead } from "../config-view/render";
import { resetApi } from "../workspace/helpers";
import {
  expectNewAtUserOnly,
  groupOf,
  heading,
  preview,
  setUpRows,
  withLevelItems,
} from "./fixtures";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/config/configApi", async () =>
  (await import("../config-view/mocks")).createConfigApiMock(),
);
vi.mock("react-virtuoso", async () => (await import("../helpers/virtuoso")).mockVirtuoso());

beforeEach(() => {
  resetApi();
  resetConfigApi();
  setUpRows();
  localStorage.clear();
  configMocks.configNew = vi.fn().mockResolvedValue(preview("keybindings.json", "fake-preview-kb"));
});
afterEach(cleanup);

test("keyboard_group_lists_keybindings", async () => {
  configMocks.configOverview.mockResolvedValue(
    withLevelItems([
      item("cfg-40", "project", "outputStyle", "fake-style"),
      item("cfg-50", "user", "keybindings", "keybindings.json", {
        path: "/home/fake/.agent/keybindings.json",
      }),
    ]),
  );
  await renderView();
  await waitRead();
  const panel = await openTab("Files");

  const styles = heading(panel, "Output styles");
  const keyboard = heading(panel, "Keyboard");
  expect(follows(styles, keyboard)).toBe(true);
  const row = rowWith(panel, "keybindings.json", ["User"]);
  expect(codeTexts(row)).toContain("keybindings.json");
  expect(follows(keyboard, row)).toBe(true);
  expect(follows(rowWith(panel, "fake-style", ["Project"]), keyboard)).toBe(true);
  cleanup();

  configMocks.configOverview.mockResolvedValue(overview());
  await renderView();
  await waitRead(2);
  const folder = screen.getByRole("combobox", { name: "Folder" }) as HTMLSelectElement;
  const alpha = within(folder).getByRole("option", { name: "alpha" }) as HTMLOptionElement;
  fireEvent.change(folder, { target: { value: alpha.value } });
  await waitRead(3);
  expect(configMocks.configOverview).toHaveBeenLastCalledWith("/fake/alpha");
  const empty = await openTab("Files");
  const group = groupOf(heading(empty, "Keyboard"), /^New/);
  const create = within(group).getByRole("button", { name: /^New/ });
  expect(create).toBeEnabled();
  fireEvent.click(create);
  await expectNewAtUserOnly("keybindings");
});
