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

test("Review again after a conflict reads the file's hash afresh", async () => {
  await renderForm(
    { kind: "model", target: { level: "user", folder: null } },
    overview([settingsView("user", [["model", plain("fake-model-a")]])], { folder: null }),
  );
  await findReview();
  typeInto(screen.getByRole("textbox", { name: /model/i }), "fake-model-b");
  await waitFor(() => expect(reviewButton()).toBeEnabled());
  api.configSave.mockResolvedValueOnce({ kind: "conflict" });
  api.configPreview.mockResolvedValue(preview());
  api.configOverview.mockResolvedValue(
    overview(
      [
        settingsView("user", [["model", plain("fake-model-c")]], {
          baseHash: "fake-hash-fresh",
        }),
      ],
      { folder: null },
    ),
  );
  fireEvent.click(reviewButton());
  fireEvent.click(within(await findReviewDialog()).getByRole("button", { name: "Save" }));
  fireEvent.click(await screen.findByRole("button", { name: "Review again" }));
  await waitFor(() => expect(api.configPreview).toHaveBeenCalledTimes(2));
  expect(api.configOverview).toHaveBeenCalledWith(null);
  expect(api.configPreview.mock.calls[1]?.[2]).toBe("fake-hash-fresh");
});
