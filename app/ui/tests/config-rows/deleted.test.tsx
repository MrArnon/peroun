import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { DeletedFile } from "../../src/config/types";
import { item } from "../config-view/fixtures";
import { configMocks, resetConfigApi } from "../config-view/mocks";
import { follows, openTab, renderView, rowWith, textOf, waitRead } from "../config-view/render";
import { resetApi } from "../workspace/helpers";
import { heading, preview, setUpRows, withLevelItems } from "./fixtures";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/config/configApi", async () =>
  (await import("../config-view/mocks")).createConfigApiMock(),
);
vi.mock("react-virtuoso", async () => (await import("../helpers/virtuoso")).mockVirtuoso());

const AGENT_PATH = "/home/fake/.agent/agents/fake-old-agent.md";
const NOTES_PATH = "/fake/alpha/.agent/fake-old-notes.md";

const DELETED: DeletedFile[] = [
  {
    id: "del-1",
    level: "user",
    kind: "agent",
    label: "fake-old-agent.md",
    path: AGENT_PATH,
    backups: [
      { id: "fake-backup-1b", ms: Date.UTC(2026, 5, 6, 7, 8, 9), bytes: 2048 },
      { id: "fake-backup-1a", ms: Date.UTC(2026, 0, 2, 3, 4, 5), bytes: 512 },
    ],
  },
  {
    id: "del-2",
    level: "project",
    kind: "instructions",
    label: "fake-old-notes.md",
    path: NOTES_PATH,
    backups: [{ id: "fake-backup-2a", ms: Date.UTC(2026, 2, 3, 4, 5, 6), bytes: 300 }],
  },
];

beforeEach(() => {
  resetApi();
  resetConfigApi();
  setUpRows();
  localStorage.clear();
  configMocks.configOverview.mockResolvedValue(
    withLevelItems([item("cfg-40", "project", "outputStyle", "fake-style")]),
  );
  configMocks.configDeleted.mockResolvedValue(DELETED);
  configMocks.configRestoreDeleted = vi
    .fn()
    .mockResolvedValue(preview("fake-old-agent.md", "fake-preview-restore"));
  configMocks.configSave = vi.fn().mockResolvedValue({ kind: "saved", itemId: "cfg-41" });
});
afterEach(cleanup);

const backupButtons = (scope: HTMLElement) =>
  within(scope)
    .queryAllByRole("button")
    .filter((b) => !/^Back$/.test(b.textContent?.trim() ?? ""))
    .filter((b) =>
      /restore|\d/i.test(`${b.textContent ?? ""} ${b.getAttribute("aria-label") ?? ""}`),
    );

test("deleted_files_list_and_restore_through_review", async () => {
  await renderView();
  await waitRead();
  const panel = await openTab("Files");
  expect(configMocks.configDeleted).not.toHaveBeenCalled();
  const open = within(panel).getByRole("button", { name: /^Deleted files/ });
  expect(follows(heading(panel, "Output styles"), open)).toBe(true);
  expect(follows(rowWith(panel, "fake-style", ["Project"]), open)).toBe(true);

  fireEvent.click(open);
  await waitFor(() => expect(configMocks.configDeleted).toHaveBeenCalledTimes(1));
  expect(await screen.findByRole("button", { name: /^Back/ })).toBeInTheDocument();

  const agent = await waitFor(() =>
    rowWith(document.body, AGENT_PATH, ["fake-old-agent.md", "User"]),
  );
  expect(textOf(agent)).not.toContain(NOTES_PATH);
  expect(textOf(agent)).toMatch(/512/);
  expect(textOf(agent)).toMatch(/2(\.0)?\s?KiB|2,?048/);
  const notes = rowWith(document.body, NOTES_PATH, ["fake-old-notes.md", "Project"]);
  expect(textOf(notes)).not.toContain(AGENT_PATH);
  expect(textOf(notes)).toMatch(/300/);
  expect(backupButtons(notes)).toHaveLength(1);

  const choices = backupButtons(agent);
  expect(choices).toHaveLength(2);
  const reads = configMocks.configOverview.mock.calls.length;
  fireEvent.click(choices[1] as HTMLElement);
  await waitFor(() =>
    expect(configMocks.configRestoreDeleted).toHaveBeenCalledWith("del-1", "fake-backup-1a"),
  );
  const dialog = await screen.findByRole("dialog", { name: /^Review changes to/ });
  expect(textOf(dialog)).toContain("fake-old-agent.md");
  expect(configMocks.configSave).not.toHaveBeenCalled();

  fireEvent.click(await within(dialog).findByRole("button", { name: "Save" }));
  await waitFor(() => expect(configMocks.configSave).toHaveBeenCalledWith("fake-preview-restore"));
  await waitFor(() => expect(configMocks.configDeleted).toHaveBeenCalledTimes(2));
  await waitFor(() => expect(configMocks.configOverview.mock.calls.length).toBeGreaterThan(reads));
});
