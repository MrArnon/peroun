import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { MASK, MAX_RULE_CHARS } from "../../src/config/limits";
import { FOLDER, overview, plain, settingsView } from "./fixtures";
import {
  api,
  emptyFields,
  expectReviewBlocked,
  findReview,
  fresh,
  renderForm,
  resetApi,
  reviewButton,
  reviewEdits,
  section,
  typeAndCommit,
  typeInto,
} from "./helpers";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("../../src/config/configApi", async () => (await import("./helpers")).configApiMock());

beforeEach(resetApi);
afterEach(cleanup);

const allow = () => section(/^Allow\b/);

async function permissions() {
  const view = settingsView("project", [["permissions.allow", plain(["Bash(fake-tool:*)"])]]);
  await renderForm(
    { kind: "permissions", target: { level: "project", folder: FOLDER } },
    overview([view]),
  );
  await findReview();
}

async function environment() {
  const view = settingsView("user", [["env.FAKE_MODE", plain("fake-mode-on")]]);
  await renderForm(
    { kind: "environment", target: { level: "user", folder: null } },
    overview([view], { folder: null }),
  );
  await findReview();
}

function addVariable(): [HTMLElement, HTMLElement] {
  fireEvent.click(screen.getByRole("button", { name: /^Add variable/ }));
  const empty = emptyFields();
  expect(empty.length).toBeGreaterThanOrEqual(2);
  return [empty[0], empty[1]];
}

test("forms_never_send_a_mask", async () => {
  await permissions();
  fireEvent.click(within(allow()).getByRole("button", { name: /^Add rule/ }));
  typeAndCommit(emptyFields(allow())[0], `Bash(fake-curl ${MASK})`);
  expect(await screen.findByText(/Type the value in full/)).toBeInTheDocument();
  await expectReviewBlocked();

  fresh();
  await environment();
  typeInto(screen.getByDisplayValue("fake-mode-on"), `fake-${MASK}-value`);
  expect(await screen.findByText(/Type the value in full/)).toBeInTheDocument();
  await expectReviewBlocked();

  fresh();
  await environment();
  const [name, value] = addVariable();
  typeInto(name, "FAKE_NEW");
  typeInto(value, MASK);
  expect(await screen.findByText(/Type the value in full/)).toBeInTheDocument();
  await expectReviewBlocked();
  expect(api.configPreview).not.toHaveBeenCalled();
});

test("forms_check_limits_before_sending", async () => {
  await permissions();
  fireEvent.click(within(allow()).getByRole("button", { name: /^Add rule/ }));
  const field = emptyFields(allow())[0];
  typeAndCommit(field, "x".repeat(MAX_RULE_CHARS + 1));
  await expectReviewBlocked();

  fresh();
  await permissions();
  fireEvent.click(within(allow()).getByRole("button", { name: /^Add rule/ }));
  typeAndCommit(emptyFields(allow())[0], "x".repeat(MAX_RULE_CHARS));
  expect(await reviewEdits()).toEqual([
    { op: "insert", path: ["permissions", "allow"], index: 1, value: "x".repeat(MAX_RULE_CHARS) },
  ]);

  fresh();
  await environment();
  const [badName, badValue] = addVariable();
  typeInto(badName, "9FAKE-NAME");
  typeInto(badValue, "fake-value");
  await expectReviewBlocked();

  fresh();
  await environment();
  const [dupName, dupValue] = addVariable();
  typeInto(dupName, "FAKE_MODE");
  typeInto(dupValue, "fake-other");
  await expectReviewBlocked();

  typeInto(dupName, "FAKE_GOOD");
  await waitFor(() => expect(reviewButton()).toBeEnabled());
  expect(await reviewEdits()).toEqual([
    { op: "set", path: ["env", "FAKE_GOOD"], value: "fake-other" },
  ]);
});
