import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { overview, plain, preview, settingsView } from "../config-forms/fixtures";
import {
  api,
  findReview,
  findReviewDialog,
  renderForm,
  resetApi,
  reviewButton,
  typeInto,
} from "../config-forms/helpers";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("react-virtuoso", async () => (await import("../helpers/virtuoso")).mockVirtuoso());
vi.mock("../../src/config/configApi", async () =>
  (await import("../config-forms/helpers")).configApiMock(),
);

beforeEach(resetApi);
afterEach(cleanup);

async function modelForm() {
  await renderForm(
    { kind: "model", target: { level: "user", folder: null } },
    overview([settingsView("user", [["model", plain("fake-model-a")]])], { folder: null }),
  );
  await findReview();
  typeInto(screen.getByRole("textbox", { name: /model/i }), "fake-model-b");
  await waitFor(() => expect(reviewButton()).toBeEnabled());
  fireEvent.click(reviewButton());
  return findReviewDialog();
}

test("a failed save offers Review again instead of the spent preview", async () => {
  api.configPreview
    .mockResolvedValueOnce(preview({ previewId: "fake-preview-1" }))
    .mockResolvedValueOnce(preview({ previewId: "fake-preview-2" }));
  api.configSave
    .mockRejectedValueOnce(new Error("The review expired; review it again"))
    .mockResolvedValueOnce({ kind: "saved", itemId: "cfg-settings-user" });
  const dialog = await modelForm();
  fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
  const again = await within(dialog).findByRole("button", { name: "Review again" });
  expect(within(dialog).queryByRole("button", { name: "Save" })).toBeNull();
  fireEvent.click(again);
  await waitFor(() => expect(api.configPreview).toHaveBeenCalledTimes(2));
  fireEvent.click(await within(dialog).findByRole("button", { name: "Save" }));
  await waitFor(() => expect(api.configSave).toHaveBeenLastCalledWith("fake-preview-2"));
});

test("an invalid answer leaves no Save on the spent preview", async () => {
  api.configSave.mockResolvedValueOnce({
    kind: "invalid",
    problems: [{ path: "model", message: "Fake invalid problem" }],
  });
  const dialog = await modelForm();
  fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
  expect(await within(dialog).findByText(/Fake invalid problem/)).toBeInTheDocument();
  expect(within(dialog).queryByRole("button", { name: "Save" })).toBeNull();
  fireEvent.click(within(dialog).getByRole("button", { name: "Review again" }));
  await waitFor(() => expect(api.configPreview).toHaveBeenCalledTimes(2));
  expect(api.configSave).toHaveBeenCalledTimes(1);
});
