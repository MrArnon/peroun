import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { FOLDER, overview } from "../config-forms/fixtures";
import {
  api,
  findReview,
  findReviewDialog,
  renderForm,
  resetApi,
  reviewButton,
} from "../config-forms/helpers";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("react-virtuoso", async () => (await import("../helpers/virtuoso")).mockVirtuoso());
vi.mock("../../src/config/configApi", async () =>
  (await import("../config-forms/helpers")).configApiMock(),
);

beforeEach(resetApi);
afterEach(cleanup);

test("New instructions asks only the level and names the file it creates", async () => {
  await renderForm(
    { kind: "new", target: { level: "project", folder: FOLDER }, itemKind: "instructions" },
    overview([]),
  );
  await findReview();
  expect(screen.queryByRole("textbox", { name: /name/i })).toBeNull();
  expect(document.body.textContent).toContain("Creates CLAUDE.md at Project level");
  fireEvent.change(screen.getByRole("combobox", { name: /level/i }), {
    target: { value: "local" },
  });
  expect(document.body.textContent).toContain("Creates CLAUDE.local.md at Local level");
  expect(within(document.body).getByText("CLAUDE.local.md").closest("code")).not.toBeNull();
  await waitFor(() => expect(reviewButton()).toBeEnabled());
  fireEvent.click(reviewButton());
  await waitFor(() =>
    expect(api.configNew).toHaveBeenCalledWith("local", FOLDER, "instructions", ""),
  );
  await findReviewDialog();
});
