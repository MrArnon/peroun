import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { MAX_PROFILE_NAME_CHARS } from "../../src/config/limits";
import type { ConfigOverview, Level, Masked } from "../../src/config/types";
import { hidden, overview, plain, preview, settingsView } from "../config-forms/fixtures";
import {
  findReview,
  findReviewDialog,
  queryReviewDialog,
  renderForm,
  rowWith,
  typeInto,
} from "../config-forms/helpers";
import { follows, hasLine, shownText } from "../config-hooks/helpers";
import { api, MOVE_PREVIEW_ID, PROFILE, SETTINGS_ID, setPlatform } from "./helpers";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("react-virtuoso", async () => (await import("../helpers/virtuoso")).mockVirtuoso());
vi.mock("../../src/config/configApi", async () => (await import("./helpers")).configApiMock());

beforeEach(async () => (await import("./helpers")).resetApi());
afterEach(cleanup);

const MOVE = /^Move to a connection profile/;
const WARNING =
  "Sessions that use your own settings no longer get this key; start them with the profile fake-profile instead.";
const BACKUPS_LEFT = "2 backups of this file still hold the key; delete them from Backups";

const ROWS: Array<[string, Masked]> = [
  ["env.ANTHROPIC_API_KEY", hidden()],
  ["env.ANTHROPIC_AUTH_TOKEN", hidden()],
  ["env.anthropic_api_key", hidden()],
  ["env.FAKE_API_TOKEN", hidden()],
  ["env.ANTHROPIC_BASE_URL", plain("https://fake.example.invalid")],
];

function envOverview(readOnly: string | null = null): ConfigOverview {
  const views = (["managed", "user"] as const).map((level) => settingsView(level, ROWS));
  const ov = overview(views, { folder: null });
  return {
    ...ov,
    levels: ov.levels.map((l) => (l.level === "user" && readOnly ? { ...l, readOnly } : l)),
  };
}

async function envForm(ov: ConfigOverview = envOverview(), level: Level = "user") {
  await renderForm({ kind: "environment", target: { level, folder: null } }, ov);
  // With no writable level the form shows only its no-level line.
  if (writableIn(ov)) await findReview();
  else await screen.findByText("No level can be written here");
}

const writableIn = (ov: ConfigOverview) =>
  ov.levels.some((l) => l.level !== "managed" && l.readOnly === null);

const moveIn = (name: string) => within(rowWith(name)).queryByRole("button", { name: MOVE });
const enabledMoves = () =>
  screen.queryAllByRole("button", { name: MOVE }).filter((b) => !(b as HTMLButtonElement).disabled);

const profileField = () => screen.findByRole("textbox", { name: /Profile name/ });

// The move's own Review: the first one after the profile name field.
function moveReview(field: HTMLElement): HTMLButtonElement {
  const all = screen.getAllByRole("button", { name: /^Review/ });
  const after = all.filter((b) => follows(field, b));
  const found = after[0] ?? all[all.length - 1];
  return found as HTMLButtonElement;
}

async function openMove(name = "ANTHROPIC_API_KEY") {
  const button = moveIn(name);
  if (!button) throw new Error(`no move action on ${name}`);
  fireEvent.click(button);
  return profileField();
}

test("move_key_offered_on_the_two_entries", async () => {
  for (const platform of ["MacIntel", "Win32"] as const) {
    const spy = setPlatform(platform);
    await envForm();
    expect(moveIn("ANTHROPIC_API_KEY")).not.toBeNull();
    expect(moveIn("ANTHROPIC_AUTH_TOKEN")).not.toBeNull();
    expect(moveIn("anthropic_api_key")).toBeNull();
    expect(moveIn("FAKE_API_TOKEN")).toBeNull();
    expect(moveIn("ANTHROPIC_BASE_URL")).toBeNull();
    expect(screen.getAllByRole("button", { name: MOVE })).toHaveLength(2);
    spy.mockRestore();
    cleanup();
  }

  await envForm(envOverview("Fake read-only line for this level"));
  expect(enabledMoves()).toHaveLength(0);
  cleanup();

  // A managed target opens on a writable level, so the user level is ruled here too.
  await envForm(envOverview("Fake read-only line for this level"), "managed");
  expect(enabledMoves()).toHaveLength(0);
  expect(api.configMoveKey).not.toHaveBeenCalled();
});

test("move_key_asks_a_name_and_reviews", async () => {
  api.configMoveKey.mockResolvedValue(preview({ previewId: MOVE_PREVIEW_ID, warnings: [WARNING] }));
  api.configSave.mockResolvedValue({ kind: "saved", itemId: SETTINGS_ID, warning: BACKUPS_LEFT });
  await envForm();
  const field = await openMove();
  expect((field as HTMLInputElement).value).toBe("");
  expect(moveReview(field)).toBeDisabled();

  typeInto(field, "x".repeat(MAX_PROFILE_NAME_CHARS + 1));
  await waitFor(() => expect(moveReview(field)).toBeDisabled());
  typeInto(field, "x".repeat(MAX_PROFILE_NAME_CHARS));
  await waitFor(() => expect(moveReview(field)).toBeEnabled());
  typeInto(field, "");
  await waitFor(() => expect(moveReview(field)).toBeDisabled());
  fireEvent.click(moveReview(field));
  expect(api.configMoveKey).not.toHaveBeenCalled();

  typeInto(field, PROFILE);
  await waitFor(() => expect(moveReview(field)).toBeEnabled());
  expect(shownText()).toMatch(
    new RegExp(`\\b${PROFILE.length}\\D{1,8}${MAX_PROFILE_NAME_CHARS}\\b`),
  );
  fireEvent.click(moveReview(field));
  await waitFor(() =>
    expect(api.configMoveKey).toHaveBeenCalledWith(SETTINGS_ID, "ANTHROPIC_API_KEY", PROFILE),
  );
  const dialog = await findReviewDialog();
  expect(dialog.textContent).toContain(WARNING);

  fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
  await waitFor(() => expect(api.configSave).toHaveBeenCalledWith(MOVE_PREVIEW_ID));
  await waitFor(() => expect(queryReviewDialog()).toBeNull());
  await waitFor(() => expect(hasLine(BACKUPS_LEFT)).toBe(true));
  expect(api.configPreview).not.toHaveBeenCalled();

  cleanup();
  api.configMoveKey.mockClear();
  await envForm();
  const token = await openMove("ANTHROPIC_AUTH_TOKEN");
  typeInto(token, PROFILE);
  await waitFor(() => expect(moveReview(token)).toBeEnabled());
  fireEvent.click(moveReview(token));
  await waitFor(() =>
    expect(api.configMoveKey).toHaveBeenCalledWith(SETTINGS_ID, "ANTHROPIC_AUTH_TOKEN", PROFILE),
  );
});

test("move_key_never_sends_a_value", async () => {
  api.configMoveKey.mockResolvedValue(preview({ previewId: MOVE_PREVIEW_ID, warnings: [WARNING] }));
  api.configSave.mockResolvedValue({ kind: "saved", itemId: SETTINGS_ID, warning: null });
  await envForm();
  const row = () => rowWith("ANTHROPIC_API_KEY");
  expect(within(row()).getByText("Hidden")).toBeInTheDocument();
  const field = await openMove();
  expect(within(row()).getByText("Hidden")).toBeInTheDocument();
  typeInto(field, PROFILE);
  await waitFor(() => expect(moveReview(field)).toBeEnabled());
  fireEvent.click(moveReview(field));
  const dialog = await findReviewDialog();
  fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
  await waitFor(() => expect(api.configSave).toHaveBeenCalledTimes(1));
  await waitFor(() => expect(queryReviewDialog()).toBeNull());

  expect(api.configMoveKey).toHaveBeenCalledTimes(1);
  expect(api.configMoveKey.mock.calls[0]).toEqual([SETTINGS_ID, "ANTHROPIC_API_KEY", PROFILE]);
  expect(api.configSave.mock.calls[0]).toEqual([MOVE_PREVIEW_ID]);
  expect(api.configPreview).not.toHaveBeenCalled();
  const allowed = new Set([SETTINGS_ID, "ANTHROPIC_API_KEY", PROFILE, MOVE_PREVIEW_ID]);
  const moveCalls = [...api.configMoveKey.mock.calls, ...api.configSave.mock.calls].flat();
  for (const arg of moveCalls) expect(allowed.has(arg as string)).toBe(true);
  expect(within(row()).getByText("Hidden")).toBeInTheDocument();
  expect(row().querySelector('input[type="password"]')).toBeNull();
});
