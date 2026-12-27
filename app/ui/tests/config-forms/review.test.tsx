import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { overview, plain, preview, settingsView } from "./fixtures";
import {
  api,
  findReview,
  findReviewDialog,
  queryReviewDialog,
  renderDiff,
  renderForm,
  resetApi,
  reviewButton,
  typeInto,
} from "./helpers";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("react-virtuoso", async () => (await import("../helpers/virtuoso")).mockVirtuoso());
vi.mock("../../src/config/configApi", async () => (await import("./helpers")).configApiMock());

beforeEach(resetApi);
afterEach(cleanup);

const CODE_LINE =
  /^This change makes the agent run code or skip prompts; you will be asked to confirm it in a system dialog[.:]?$/;
const COMMAND = "statusLine.command: fake-status --token •••";

const buttons = (dialog: HTMLElement) => within(dialog).getAllByRole("button");
const saveIn = (dialog: HTMLElement) => within(dialog).getByRole("button", { name: /^Sav/ });

test("review_dialog_shows_diff_problems_and_reach", async () => {
  const shown = preview({
    warnings: ["Fake warning \u202E reversed"],
    commands: [COMMAND],
    reach: { sessions: 2, restart: 1, categories: ["status line"] },
  });
  const props = await renderDiff({ preview: shown });
  const dialog = await findReviewDialog();
  const title = within(dialog).getByRole("heading", { name: /Review changes to/ });
  expect(title.querySelector("code")?.textContent).toBe("settings.json");
  expect(
    within(dialog).getByText("/fake/work/.claude/settings.json").closest("code"),
  ).not.toBeNull();
  await waitFor(() => expect(dialog.textContent).toContain('"model": "fake-model-b"'));
  expect(dialog.textContent).toContain('"model": "fake-model-a"');
  expect(dialog.textContent).toContain("<U+202E>");
  expect(dialog.textContent).not.toContain("\u202E");
  expect(within(dialog).getByText(CODE_LINE)).toBeInTheDocument();
  expect(within(dialog).getByText(COMMAND).closest("code")).not.toBeNull();
  expect(
    within(dialog).getByText(/Reaches 2 open sessions; 1 needs a restart/),
  ).toBeInTheDocument();

  const all = buttons(dialog);
  const cancel = within(dialog).getByRole("button", { name: "Cancel" });
  expect(all.indexOf(cancel)).toBeLessThan(all.indexOf(saveIn(dialog)));
  await waitFor(() => expect(document.activeElement).toBe(cancel));
  expect(saveIn(dialog)).toBeEnabled();
  fireEvent.click(saveIn(dialog));
  expect(props.onSave).toHaveBeenCalledTimes(1);
  fireEvent.click(cancel);
  expect(props.onCancel).toHaveBeenCalledTimes(1);
  fireEvent.keyDown(document.activeElement ?? dialog, { key: "Escape", code: "Escape" });
  expect(props.onCancel).toHaveBeenCalledTimes(2);

  props.rerender({ busy: true, outcome: "Fake outcome line" });
  const busy = saveIn(await findReviewDialog());
  expect(busy.hasAttribute("disabled") || busy.getAttribute("aria-busy") === "true").toBe(true);
  expect(screen.getByText("Fake outcome line")).toBeInTheDocument();

  cleanup();
  await renderDiff({ preview: preview() });
  const quiet = await findReviewDialog();
  expect(within(quiet).queryByText(/Reaches/)).toBeNull();
  expect(within(quiet).queryByText(CODE_LINE)).toBeNull();

  cleanup();
  await renderForm(
    { kind: "model", target: { level: "user", folder: null } },
    overview([settingsView("user", [["model", plain("fake-model-a")]])], { folder: null }),
  );
  const review = await findReview();
  typeInto(screen.getByRole("textbox", { name: /model/i }), "fake-model-b");
  await waitFor(() => expect(review).toBeEnabled());
  review.focus();
  fireEvent.click(review);
  const opened = await findReviewDialog();
  fireEvent.keyDown(document.activeElement ?? opened, { key: "Escape", code: "Escape" });
  await waitFor(() => expect(queryReviewDialog()).toBeNull());
  await waitFor(() => expect(document.activeElement).toBe(reviewButton()));
  expect(api.configSave).not.toHaveBeenCalled();
});

test("problems_disable_save", async () => {
  const props = await renderDiff({
    preview: preview({
      previewId: null,
      problems: [
        { path: "permissions.allow[1]", message: "Fake problem one" },
        { path: "model", message: "Fake problem \u202E two" },
      ],
    }),
  });
  const dialog = await findReviewDialog();
  const items = within(dialog).getAllByRole("listitem");
  const first = items.find((i) => i.textContent?.includes("Fake problem one"));
  const second = items.find((i) => i.textContent?.includes("Fake problem <U+202E> two"));
  expect(first?.textContent).toContain("permissions.allow[1]");
  expect(second?.textContent).toContain("model");
  expect(dialog.textContent).not.toContain("\u202E");
  expect(saveIn(dialog)).toBeDisabled();
  fireEvent.click(saveIn(dialog));
  expect(props.onSave).not.toHaveBeenCalled();

  cleanup();
  await renderDiff({ preview: preview() });
  expect(saveIn(await findReviewDialog())).toBeEnabled();
});

const CONFLICT = "The file changed since it was read; review it again";

async function modelForm() {
  const onDone = await renderForm(
    { kind: "model", target: { level: "user", folder: null } },
    overview([settingsView("user", [["model", plain("fake-model-a")]])], { folder: null }),
  );
  await findReview();
  typeInto(screen.getByRole("textbox", { name: /model/i }), "fake-model-b");
  await waitFor(() => expect(reviewButton()).toBeEnabled());
  fireEvent.click(reviewButton());
  return { onDone, dialog: await findReviewDialog() };
}

test("save_reports_conflict_and_cancel", async () => {
  api.configPreview
    .mockResolvedValueOnce(preview({ previewId: "fake-preview-1" }))
    .mockResolvedValueOnce(preview({ previewId: "fake-preview-2" }));
  api.configSave
    .mockResolvedValueOnce({ kind: "conflict" })
    .mockResolvedValueOnce({ kind: "cancelled" })
    .mockResolvedValueOnce({ kind: "saved", itemId: "cfg-settings-user" });
  const { onDone, dialog } = await modelForm();

  fireEvent.click(saveIn(dialog));
  expect(await screen.findByText(CONFLICT)).toBeInTheDocument();
  expect(api.configSave).toHaveBeenLastCalledWith("fake-preview-1");
  fireEvent.click(within(await findReviewDialog()).getByRole("button", { name: "Review again" }));
  await waitFor(() => expect(api.configPreview).toHaveBeenCalledTimes(2));
  expect(api.configPreview.mock.calls[1]).toEqual(api.configPreview.mock.calls[0]);

  const again = await findReviewDialog();
  await waitFor(() => expect(within(again).queryByText(CONFLICT)).toBeNull());
  fireEvent.click(saveIn(again));
  expect(await screen.findByText("Not saved")).toBeInTheDocument();
  expect(api.configSave).toHaveBeenLastCalledWith("fake-preview-2");
  expect(onDone).not.toHaveBeenCalled();

  fireEvent.click(saveIn(await findReviewDialog()));
  await waitFor(() => expect(onDone).toHaveBeenCalledWith(true));
  expect(api.configSave).toHaveBeenCalledTimes(3);
  await waitFor(() => expect(queryReviewDialog()).toBeNull());

  cleanup();
  resetApi();
  api.configSave.mockResolvedValueOnce({
    kind: "invalid",
    problems: [{ path: "model", message: "Fake invalid problem" }],
  });
  const invalid = await modelForm();
  fireEvent.click(saveIn(invalid.dialog));
  expect(await screen.findByText(/Fake invalid problem/)).toBeInTheDocument();
  expect(invalid.onDone).not.toHaveBeenCalledWith(true);
});
