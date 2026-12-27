import { cleanup, fireEvent, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { MASK } from "../../src/config/limits";
import type { ConfigTarget } from "../../src/config/types";
import { hidden, overview, plain, settingsView } from "./fixtures";
import {
  api,
  fields,
  findReview,
  findReviewDialog,
  noFieldHolds,
  queryReviewDialog,
  renderForm,
  resetApi,
  reviewButton,
  reviewEdits,
  rowWith,
  typeInto,
} from "./helpers";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("../../src/config/configApi", async () => (await import("./helpers")).configApiMock());

beforeEach(resetApi);
afterEach(cleanup);

const target: ConfigTarget = { level: "user", folder: null };
const SECRET = "fake-replacement-value-0000";

async function environment() {
  const view = settingsView("user", [
    ["env.FAKE_API_TOKEN", hidden()],
    ["env.FAKE_MODE", plain("fake-mode-on")],
  ]);
  await renderForm({ kind: "environment", target }, overview([view], { folder: null }));
  await findReview();
}

const secretRow = () => rowWith("FAKE_API_TOKEN");
const passwordIn = (scope: HTMLElement) =>
  scope.querySelector<HTMLInputElement>('input[type="password"]');

test("env_rows_hide_secret_values", async () => {
  await environment();
  const row = secretRow();
  expect(within(row).getByText("Hidden")).toBeInTheDocument();
  expect(within(row).getByRole("button", { name: /^Replace value/ })).toBeInTheDocument();
  expect(within(row).getByRole("button", { name: /^Remove/ })).toBeInTheDocument();
  expect(passwordIn(row)).toBeNull();
  expect(document.body.textContent).not.toContain(MASK);
  noFieldHolds(MASK);
  expect(fields(rowWith("FAKE_MODE")).some((f) => f.value === "fake-mode-on")).toBe(true);
  expect(reviewButton()).toBeDisabled();

  fireEvent.click(within(row).getByRole("button", { name: /^Remove/ }));
  expect(await reviewEdits()).toEqual([{ op: "remove", path: ["env", "FAKE_API_TOKEN"] }]);
});

test("replace_value_is_write_only", async () => {
  await environment();
  fireEvent.click(within(secretRow()).getByRole("button", { name: /^Replace value/ }));
  const field = await waitFor(() => {
    const found = passwordIn(document.body);
    expect(found).not.toBeNull();
    return found as HTMLInputElement;
  });
  typeInto(field, SECRET);
  expect(await reviewEdits()).toEqual([
    { op: "replaceHidden", path: ["env", "FAKE_API_TOKEN"], value: SECRET },
  ]);
  const dialog = await findReviewDialog();
  noFieldHolds(SECRET);
  expect(document.body.textContent).not.toContain(SECRET);

  fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
  await waitFor(() => expect(queryReviewDialog()).toBeNull());
  noFieldHolds(SECRET);
  expect(document.body.textContent).not.toContain(SECRET);
  expect(reviewButton()).toBeDisabled();
  fireEvent.click(reviewButton());
  await Promise.resolve();
  expect(api.configPreview).toHaveBeenCalledTimes(1);
});
