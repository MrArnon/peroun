import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { DeletedFile } from "../../src/config/types";
import { preview, setUpRows, withLevelItems } from "../config-rows/fixtures";
import { item } from "../config-view/fixtures";
import { configMocks, resetConfigApi } from "../config-view/mocks";
import { openTab, renderView, waitRead } from "../config-view/render";
import { resetApi } from "../workspace/helpers";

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

async function restoreFirst(after: DeletedFile[]) {
  configMocks.configDeleted.mockResolvedValueOnce(DELETED).mockResolvedValueOnce(after);
  await renderView();
  await waitRead();
  const panel = await openTab("Files");
  fireEvent.click(within(panel).getByRole("button", { name: /^Deleted files/ }));
  const backups = await screen.findByRole("list", { name: "Backups of fake-old-agent.md" });
  const restore = within(backups).getAllByRole("button")[0] as HTMLElement;
  restore.focus();
  fireEvent.click(restore);
  const dialog = await screen.findByRole("dialog", { name: /^Review changes to/ });
  fireEvent.click(await within(dialog).findByRole("button", { name: "Save" }));
  await waitFor(() => expect(configMocks.configDeleted).toHaveBeenCalledTimes(2));
  await waitFor(() => expect(screen.queryByText("fake-old-agent.md")).toBeNull());
}

test("focus stays in the list when the restored file leaves it", async () => {
  await restoreFirst([DELETED[1] as DeletedFile]);
  const list = screen.getByRole("list", { name: "Deleted files" });
  await waitFor(() => expect(document.activeElement).toBe(list));
});

test("focus moves to the empty line when the last file is restored", async () => {
  await restoreFirst([]);
  const line = await screen.findByText("No deleted files with backups");
  await waitFor(() => expect(document.activeElement).toBe(line));
});
