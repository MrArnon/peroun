import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { hidden, overview, preview, settingsView } from "../config-forms/fixtures";
import {
  findReview,
  findReviewDialog,
  renderForm,
  rowWith,
  typeInto,
} from "../config-forms/helpers";
import {
  choose,
  follows,
  HOOK_ID,
  hasLine,
  lineEl,
  renderEditor,
  SAMPLE,
} from "../config-hooks/helpers";
import {
  api,
  MOVE_PREVIEW_ID,
  optionTexts,
  PROFILE,
  runButton,
  SESSIONS,
  SETTINGS_ID,
  sampleField,
  sampleSelect,
} from "./helpers";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("react-virtuoso", async () => (await import("../helpers/virtuoso")).mockVirtuoso());
vi.mock("../../src/config/configApi", async () => (await import("./helpers")).configApiMock());

beforeEach(async () => (await import("./helpers")).resetApi());
afterEach(cleanup);

const RULED = "Fake ruled line: this level is read-only in this folder";
const NOT_STORED = "The key could not be stored in the system keychain; nothing changed";
const SAMPLE_LINE = "Fake sample refusal: this session cannot be read";
const SHELL_LINE = "Fake refused shell line";

async function askMove() {
  await renderForm(
    { kind: "environment", target: { level: "user", folder: null } },
    overview([settingsView("user", [["env.ANTHROPIC_API_KEY", hidden()]])], { folder: null }),
  );
  await findReview();
  const move = within(rowWith("ANTHROPIC_API_KEY")).getByRole("button", {
    name: /^Move to a connection profile/,
  });
  fireEvent.click(move);
  const field = await screen.findByRole("textbox", { name: /Profile name/ });
  typeInto(field, PROFILE);
  const reviews = screen.getAllByRole("button", { name: /^Review/ });
  const review = reviews.find((b) => follows(field, b)) ?? reviews[reviews.length - 1];
  await waitFor(() => expect(review).toBeEnabled());
  fireEvent.click(review);
  await waitFor(() =>
    expect(api.configMoveKey).toHaveBeenCalledWith(SETTINGS_ID, "ANTHROPIC_API_KEY", PROFILE),
  );
}

async function openPanel() {
  await renderEditor({ kind: "run", hookId: HOOK_ID });
  const select = await sampleSelect();
  await waitFor(() => expect(optionTexts(select)).toContain(SESSIONS[0].label));
  return select;
}

test("refusals_show_their_line", async () => {
  api.configMoveKey.mockRejectedValue(new Error(RULED));
  await askMove();
  await waitFor(() => expect(hasLine(RULED)).toBe(true));
  expect(screen.queryByRole("dialog", { name: /^Review changes to/ })).toBeNull();
  expect(api.configSave).not.toHaveBeenCalled();
  cleanup();

  api.configMoveKey.mockReset();
  api.configMoveKey.mockResolvedValue(preview({ previewId: MOVE_PREVIEW_ID }));
  api.configSave.mockRejectedValue(new Error(NOT_STORED));
  await askMove();
  const dialog = await findReviewDialog();
  fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
  await waitFor(() => expect(api.configSave).toHaveBeenCalledWith(MOVE_PREVIEW_ID));
  await waitFor(() => expect(hasLine(NOT_STORED)).toBe(true));
  cleanup();

  api.configSessionSample.mockRejectedValue(new Error(SAMPLE_LINE));
  const select = await openPanel();
  choose(select, SESSIONS[0].label);
  await waitFor(() => expect(hasLine(SAMPLE_LINE)).toBe(true));
  const line = lineEl(SAMPLE_LINE);
  if (line) expect(follows(select, line)).toBe(true);
  expect((await sampleField()).value).toBe(SAMPLE);
  cleanup();

  api.configHookRun.mockRejectedValue(new Error(SHELL_LINE));
  await openPanel();
  await sampleField();
  await waitFor(() => expect(runButton()).toBeEnabled());
  fireEvent.click(runButton());
  await waitFor(() => expect(api.configHookRun).toHaveBeenCalledWith(HOOK_ID, SAMPLE));
  await waitFor(() => expect(hasLine(SHELL_LINE)).toBe(true));
});
