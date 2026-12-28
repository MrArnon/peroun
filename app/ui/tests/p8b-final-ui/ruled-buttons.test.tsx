import { cleanup, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { groupOf, heading, isDisabled, setUpRows } from "../config-rows/fixtures";
import { overview } from "../config-view/fixtures";
import { configMocks, resetConfigApi } from "../config-view/mocks";
import { openTab, renderView, waitRead } from "../config-view/render";
import { resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/config/configApi", async () =>
  (await import("../config-view/mocks")).createConfigApiMock(),
);
vi.mock("react-virtuoso", async () => (await import("../helpers/virtuoso")).mockVirtuoso());

const RULED = "Fake ruling: every level here is read-only";

beforeEach(() => {
  resetApi();
  resetConfigApi();
  setUpRows();
  localStorage.clear();
  const base = overview();
  configMocks.configOverview.mockResolvedValue({
    ...base,
    levels: base.levels.map((l) =>
      ["local", "project", "user"].includes(l.level) ? { ...l, readOnly: RULED } : l,
    ),
    hooks: [],
  });
});
afterEach(cleanup);

// The line must be on screen, not only in a title a disabled button never shows.
const expectLine = (button: HTMLElement) => {
  expect(isDisabled(button)).toBe(true);
  const id = button.getAttribute("aria-describedby");
  expect(id).toBeTruthy();
  const line = document.getElementById(id as string);
  expect(line?.textContent).toContain(RULED);
  expect(button.contains(line)).toBe(false);
};

test("a ruled Add hook shows its line with no hooks listed", async () => {
  await renderView();
  await waitRead();
  const hooks = await openTab("Hooks");
  expectLine(within(hooks).getByRole("button", { name: "Add hook" }));
});

test("a ruled New shows its line", async () => {
  await renderView();
  await waitRead();
  const files = await openTab("Files");
  expectLine(
    within(groupOf(heading(files, "Keyboard"), /^New/)).getByRole("button", { name: /^New/ }),
  );
  expectLine(
    within(groupOf(heading(files, "Instructions"), /^New/)).getByRole("button", { name: /^New/ }),
  );
});

test("a ruled Edit shows its line", async () => {
  await renderView();
  await waitRead();
  const settings = await openTab("Settings");
  const edits = within(settings).getAllByRole("button", { name: "Edit" });
  expect(edits.length).toBeGreaterThan(0);
  for (const e of edits) expectLine(e);
});
