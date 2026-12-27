import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { item, overview, plain, preview, settingsView } from "./fixtures";
import {
  api,
  findReviewDialog,
  groupOf,
  queryReviewDialog,
  renderView,
  resetApi,
  reviewButton,
  typeInto,
} from "./helpers";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("react-virtuoso", async () => (await import("../helpers/virtuoso")).mockVirtuoso());
vi.mock("../../src/config/configApi", async () => (await import("./helpers")).configApiMock());

beforeEach(() => {
  resetApi();
  localStorage.clear();
  sessionStorage.clear();
  api.configOverview.mockResolvedValue(
    overview([settingsView("user", [["model", plain("fake-model-a")]])], {
      folder: null,
      items: [item("cfg-21", "user", "agent", "fake-existing.md")],
    }),
  );
});
afterEach(cleanup);

const OPENED = "/home/fake/.claude/agents/fake-helper.md";

test("new_files_open_after_creation", async () => {
  api.configNew.mockResolvedValue(
    preview({ previewId: "fake-preview-new", label: "fake-helper.md" }),
  );
  api.configSave.mockResolvedValue({ kind: "saved", itemId: "cfg-new-1" });
  api.configOpen.mockResolvedValue(OPENED);
  const openEditor = await renderView();

  fireEvent.click(await screen.findByRole("tab", { name: /^Files/ }));
  const agents = groupOf(await screen.findByRole("heading", { name: /^Agents/ }), /^New/);
  fireEvent.click(within(agents).getByRole("button", { name: /^New/ }));
  typeInto(await screen.findByRole("textbox", { name: /name/i }), "fake-helper");
  await waitFor(() => expect(reviewButton()).toBeEnabled());
  fireEvent.click(reviewButton());
  await waitFor(() =>
    expect(api.configNew).toHaveBeenCalledWith("user", null, "agent", "fake-helper"),
  );
  const dialog = await findReviewDialog();
  expect(api.configOpen).not.toHaveBeenCalled();
  expect(openEditor).not.toHaveBeenCalled();
  const reads = api.configOverview.mock.calls.length;

  fireEvent.click(within(dialog).getByRole("button", { name: /^Save/ }));
  await waitFor(() => expect(api.configSave).toHaveBeenCalledWith("fake-preview-new"));
  await waitFor(() => expect(api.configOpen).toHaveBeenCalledWith("cfg-new-1"));
  await waitFor(() => expect(openEditor).toHaveBeenCalledWith(OPENED));
  expect(openEditor).toHaveBeenCalledTimes(1);
  await waitFor(() => expect(queryReviewDialog()).toBeNull());
  await waitFor(() => expect(api.configOverview.mock.calls.length).toBeGreaterThan(reads));
});
