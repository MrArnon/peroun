import { cleanup, fireEvent, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { resetApi } from "../workspace/helpers";
import { FILE_ITEMS, GROUPS, withItems } from "./files-fixture";
import { configMocks, resetConfigApi } from "./mocks";
import {
  codeTexts,
  follows,
  openTab,
  pressableWith,
  renderView,
  rowWith,
  textOf,
  waitRead,
} from "./render";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/config/configApi", async () => (await import("./mocks")).createConfigApiMock());

beforeEach(() => {
  resetApi();
  resetConfigApi();
  localStorage.clear();
  configMocks.configOverview.mockResolvedValue(withItems(FILE_ITEMS));
});

afterEach(() => {
  cleanup();
});

test("files_tab_groups_and_shadow_marks", async () => {
  await renderView();
  await waitRead();
  const panel = await openTab("Files");

  const headings = GROUPS.map(([name, count]) =>
    within(panel).getByRole("heading", { name: new RegExp(`^${name}\\b.*\\b${count}\\b`) }),
  );
  for (let i = 1; i < headings.length; i++) {
    expect(follows(headings[i - 1] as HTMLElement, headings[i] as HTMLElement)).toBe(true);
  }
  for (const i of FILE_ITEMS) expect(codeTexts(panel)).toContain(i.name);

  const shadowed = rowWith(panel, "Fake user reviewer", ["fake-reviewer"]);
  expect(textOf(shadowed)).toContain("Overridden by Project");
  expect(textOf(shadowed)).toContain("User");
  const winner = rowWith(panel, "Fake project reviewer", ["fake-reviewer"]);
  expect(textOf(winner)).not.toContain("Overridden");
  expect(textOf(winner)).toContain("Project");

  const broken = rowWith(panel, "Fake front matter problem at line 2", ["fake-broken"]);
  expect(textOf(broken)).not.toContain("fake-reviewer");
  const readOnly = rowWith(panel, "Fake read-only reason", ["fake-style"]);
  expect(textOf(readOnly)).toContain("Project");
});

test("selecting_a_file_opens_the_editor", async () => {
  configMocks.configOpen.mockImplementation((id: string) =>
    id === "cfg-15"
      ? Promise.reject("fake: the file could not be opened")
      : Promise.resolve(`/fake/opened/${id}.md`),
  );
  const { openEditor } = await renderView();
  await waitRead();
  const panel = await openTab("Files");

  fireEvent.click(pressableWith(rowWith(panel, "fake-skill", ["User"]), "fake-skill"));
  await waitFor(() => expect(configMocks.configOpen).toHaveBeenCalledWith("cfg-16"));
  await waitFor(() => expect(openEditor).toHaveBeenCalledWith("/fake/opened/cfg-16.md"));
  expect(openEditor).toHaveBeenCalledTimes(1);

  const command = rowWith(panel, "fake-ns:fake-cmd", ["User"]);
  fireEvent.click(pressableWith(command, "fake-ns:fake-cmd"));
  await waitFor(() => expect(configMocks.configOpen).toHaveBeenCalledWith("cfg-15"));
  await waitFor(() =>
    expect(textOf(rowWith(panel, "fake-ns:fake-cmd", ["User"]))).toContain(
      "fake: the file could not be opened",
    ),
  );
  expect(openEditor).toHaveBeenCalledTimes(1);
});
