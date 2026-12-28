import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { hidden, overview, preview, settingsView } from "../config-forms/fixtures";
import {
  findReview,
  findReviewDialog,
  queryReviewDialog,
  renderForm,
  rowWith,
  typeInto,
} from "../config-forms/helpers";
import { choose, HOOK_ID, renderEditor } from "../config-hooks/helpers";
import {
  api,
  MOVE_PREVIEW_ID,
  optionTexts,
  PATTERN_NOTE,
  PROFILE,
  SESSION_SAMPLE,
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

const MOVE = /^Move to a connection profile/;
const REFUSED = "Fake refusal for the first key";

async function keysForm() {
  await renderForm(
    { kind: "environment", target: { level: "user", folder: null } },
    overview(
      [
        settingsView("user", [
          ["env.ANTHROPIC_API_KEY", hidden()],
          ["env.ANTHROPIC_AUTH_TOKEN", hidden()],
        ]),
      ],
      { folder: null },
    ),
  );
  await findReview();
}

const moveOf = (name: string) => within(rowWith(name)).queryByRole("button", { name: MOVE });
const moveReview = (name: string) =>
  screen.getByRole("button", { name: `Review the move of ${name}` });

async function openMove(name: string) {
  const button = moveOf(name);
  if (!button) throw new Error(`no move on ${name}`);
  fireEvent.click(button);
  const field = await screen.findByRole("textbox", { name: /Profile name/ });
  await waitFor(() => expect(document.activeElement).toBe(field));
  return field;
}

test("a_saved_move_marks_the_row_moved", async () => {
  api.configMoveKey.mockResolvedValue(preview({ previewId: MOVE_PREVIEW_ID }));
  api.configSave.mockResolvedValue({ kind: "saved", itemId: SETTINGS_ID, warning: null });
  await keysForm();
  const field = await openMove("ANTHROPIC_API_KEY");
  typeInto(field, PROFILE);
  fireEvent.click(moveReview("ANTHROPIC_API_KEY"));
  const dialog = await findReviewDialog();
  fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
  await waitFor(() => expect(queryReviewDialog()).toBeNull());

  const row = rowWith("ANTHROPIC_API_KEY");
  await waitFor(() => expect(row.textContent).toContain(`Moved to the connection profile`));
  expect(row.textContent).toContain(PROFILE);
  expect(within(row).getByText("Hidden")).toBeInTheDocument();
  expect(within(row).queryAllByRole("button")).toHaveLength(0);
  expect(screen.queryByRole("textbox", { name: /Profile name/ })).toBeNull();
  expect(screen.getAllByRole("button", { name: MOVE })).toHaveLength(1);
  expect(row.contains(document.activeElement)).toBe(true);
  expect(screen.queryByRole("status", { name: /backups/i })).toBeNull();
});

test("a_refusal_stays_with_its_row_and_cancel_returns_focus", async () => {
  api.configMoveKey.mockRejectedValue(new Error(REFUSED));
  await keysForm();
  const field = await openMove("ANTHROPIC_API_KEY");
  typeInto(field, PROFILE);
  fireEvent.click(moveReview("ANTHROPIC_API_KEY"));
  await screen.findByText(REFUSED);

  fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  await waitFor(() => expect(document.activeElement).toBe(moveOf("ANTHROPIC_API_KEY")));

  await openMove("ANTHROPIC_AUTH_TOKEN");
  expect(screen.queryByText(REFUSED)).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  await openMove("ANTHROPIC_API_KEY");
  expect(screen.queryByText(REFUSED)).toBeNull();
});

test("sample_source_errors_announce_and_labels_show_marks", async () => {
  api.configSampleSessions.mockResolvedValue([
    { key: "fake-session-key-9", label: "fake\u202efolder" },
    ...SESSIONS,
  ]);
  api.configSessionSample.mockImplementation(async (_hook: string, key: string) => {
    if (key === SESSIONS[0].key) throw new Error("Fake sample refusal");
    return { sample: SESSION_SAMPLE, note: PATTERN_NOTE };
  });
  await renderEditor({ kind: "run", hookId: HOOK_ID });
  const select = await sampleSelect();
  await waitFor(() => expect(optionTexts(select)).toContain("fake<U+202E>folder"));

  choose(select, SESSIONS[0].label);
  expect((await screen.findByRole("alert")).textContent).toContain("Fake sample refusal");

  choose(select, SESSIONS[1].label);
  const field = await waitFor(async () => {
    const f = await sampleField();
    expect(f.value).toBe(SESSION_SAMPLE);
    return f;
  });
  const note = await screen.findByText(PATTERN_NOTE);
  const described = (field.getAttribute("aria-describedby") ?? "").split(" ");
  expect(described).toContain(note.closest("[id]")?.id);
});

test("sessions_stay_choosable_when_the_recorded_sample_fails", async () => {
  api.configHookSample.mockRejectedValue(new Error("Fake recorded refusal"));
  await renderEditor({ kind: "run", hookId: HOOK_ID });
  const select = await sampleSelect();
  await waitFor(() => expect(optionTexts(select)).toContain(SESSIONS[0].label));
  const recorded = Array.from((select as HTMLSelectElement).options)[0];
  expect(recorded.disabled).toBe(true);
  choose(select, SESSIONS[0].label);
  await waitFor(async () => expect((await sampleField()).value).toBe(SESSION_SAMPLE));
});
