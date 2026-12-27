import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { api, FOLDER, overview, preview, renderEditor } from "../config-hooks/helpers";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("react-virtuoso", async () => (await import("../helpers/virtuoso")).mockVirtuoso());
vi.mock("../../src/config/configApi", async () =>
  (await import("../config-hooks/helpers")).configApiMock(),
);

beforeEach(async () => (await import("../config-hooks/helpers")).resetApi());
afterEach(cleanup);

test("a hook review whose save failed reviews again", async () => {
  api.configPreview.mockReset();
  api.configPreview
    .mockResolvedValueOnce(preview("settings.json", "fake-preview-a"))
    .mockResolvedValueOnce(preview("settings.json", "fake-preview-b"));
  api.configSave
    .mockReset()
    .mockRejectedValueOnce(new Error("The review expired; review it again"))
    .mockResolvedValue({ kind: "saved", itemId: "cfg-2" });
  await renderEditor(
    { kind: "allHooks", target: { level: "project", folder: FOLDER }, off: true },
    overview(),
  );
  fireEvent.click(screen.getByRole("button", { name: /^review/i }));
  const dialog = await screen.findByRole("dialog", { name: /^Review changes to/ });
  fireEvent.click(await within(dialog).findByRole("button", { name: "Save" }));
  fireEvent.click(await within(dialog).findByRole("button", { name: "Review again" }));
  await waitFor(() => expect(api.configPreview).toHaveBeenCalledTimes(2));
  fireEvent.click(await within(dialog).findByRole("button", { name: "Save" }));
  await waitFor(() => expect(api.configSave).toHaveBeenLastCalledWith("fake-preview-b"));
});
