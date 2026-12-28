import { cleanup, fireEvent, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { setUpRows, withLevelItems } from "../config-rows/fixtures";
import { item } from "../config-view/fixtures";
import { configMocks, resetConfigApi } from "../config-view/mocks";
import { codeTexts, openTab, renderView, rowWith, waitRead } from "../config-view/render";
import { resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/config/configApi", async () =>
  (await import("../config-view/mocks")).createConfigApiMock(),
);

const REPEAT = "Already imported";

beforeEach(() => {
  resetApi();
  resetConfigApi();
  setUpRows();
  localStorage.clear();
  configMocks.configOpen.mockImplementation((id: string) => Promise.resolve(`/fake/opened/${id}`));
});
afterEach(cleanup);

// A repeated import has an id of its own and no read-only line, yet names a file already listed.
test("a repeated import offers no open and no imports", async () => {
  configMocks.configOverview.mockResolvedValue(
    withLevelItems([
      item("cfg-10", "project", "instructions", "fake-instructions.md"),
      item("cfg-30", "project", "instructions", "fake-rules.md", {
        parent: "cfg-10",
        importSpec: "@fake-rules.md",
      }),
      item("imp-2", "project", "instructions", "fake-instructions.md", {
        parent: "cfg-30",
        importSpec: "@fake-instructions.md",
        problem: REPEAT,
      }),
      item("cfg-31", "project", "instructions", "fake-child.md", {
        parent: "imp-2",
        importSpec: "@fake-child.md",
      }),
    ]),
  );
  await renderView();
  await waitRead();
  const panel = await openTab("Files");
  fireEvent.click(within(panel).getByRole("button", { name: "Imports of fake-instructions.md" }));
  const rules = await within(panel).findByRole("button", { name: "Imports of fake-rules.md" });
  fireEvent.click(rules);
  await waitFor(() => expect(codeTexts(panel)).toContain("@fake-instructions.md"));

  const repeat = rowWith(panel, "@fake-instructions.md", [REPEAT]);
  expect(within(repeat).queryAllByRole("button")).toEqual([]);
  expect(codeTexts(panel)).not.toContain("@fake-child.md");
  fireEvent.click(within(repeat).getByText("fake-instructions.md"));
  await Promise.resolve();
  expect(configMocks.configOpen).not.toHaveBeenCalledWith("imp-2");
});
