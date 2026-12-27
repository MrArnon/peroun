import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { MAX_NEW_DEPTH } from "../../src/config/forms/checks";
import type { FormRequest, ItemKind } from "../../src/config/types";
import { FOLDER, item, overview } from "./fixtures";
import {
  api,
  expectReviewBlocked,
  findReview,
  findReviewDialog,
  fresh,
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

const ITEMS = [item("cfg-12", "project", "agent", "fake-helper.md")];
const target = { level: "project" as const, folder: FOLDER };

async function newForm(itemKind: ItemKind) {
  const onDone = await renderForm(
    { kind: "new", target, itemKind },
    overview([], { items: ITEMS }),
  );
  await findReview();
  return onDone;
}

const nameField = () => screen.getByRole("textbox", { name: /name/i });
const levelOptions = () =>
  within(screen.getByRole("combobox", { name: /level/i }))
    .getAllByRole("option")
    .map((o) => o.textContent ?? "");

function before(a: HTMLElement, b: HTMLElement) {
  return Boolean(a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING);
}

test("new_and_delete_go_through_review", async () => {
  await newForm("agent");
  expect(levelOptions()[0]).toMatch(/Project/);
  expect(levelOptions().some((o) => /Local|Managed/.test(o))).toBe(false);
  for (const bad of ["Fake Helper", "-fake", "fake_helper", "fake-group/fake-helper"]) {
    typeInto(nameField(), bad);
    await expectReviewBlocked();
  }
  expect(api.configNew).not.toHaveBeenCalled();
  typeInto(nameField(), "fake-helper");
  await waitFor(() => expect(reviewButton()).toBeEnabled());
  fireEvent.click(reviewButton());
  await waitFor(() =>
    expect(api.configNew).toHaveBeenCalledWith("project", FOLDER, "agent", "fake-helper"),
  );
  await findReviewDialog();

  fresh();
  await newForm("command");
  const folders = Array.from({ length: MAX_NEW_DEPTH }, (_, i) => `fake-${i}`);
  typeInto(nameField(), [...folders, "fake-extra", "fake-cmd"].join("/"));
  await expectReviewBlocked();
  typeInto(nameField(), [...folders, "fake-cmd"].join("/"));
  await waitFor(() => expect(reviewButton()).toBeEnabled());
  fireEvent.click(reviewButton());
  await waitFor(() =>
    expect(api.configNew).toHaveBeenCalledWith(
      "project",
      FOLDER,
      "command",
      [...folders, "fake-cmd"].join("/"),
    ),
  );

  fresh();
  await newForm("instructions");
  expect(levelOptions().some((o) => /Local/.test(o))).toBe(true);

  fresh();
  const onDone = await renderForm(
    { kind: "delete", itemId: "cfg-12" },
    overview([], { items: ITEMS }),
  );
  await waitFor(() =>
    expect(document.body.textContent).toContain(
      "Delete fake-helper.md from Project? A backup is kept.",
    ),
  );
  expect(screen.getByText("fake-helper.md").closest("code")).not.toBeNull();
  const cancel = screen.getByRole("button", { name: "Cancel" });
  const remove = screen.getByRole("button", { name: /^Delete/ });
  expect(before(cancel, remove)).toBe(true);
  expect(api.configDelete).not.toHaveBeenCalled();
  fireEvent.click(remove);
  await waitFor(() => expect(api.configDelete).toHaveBeenCalledWith("cfg-12"));
  await findReviewDialog();
  expect(onDone).not.toHaveBeenCalledWith(true);

  fresh();
  const cancelled = await renderForm(
    { kind: "delete", itemId: "cfg-12" },
    overview([], { items: ITEMS }),
  );
  fireEvent.click(await screen.findByRole("button", { name: "Cancel" }));
  await waitFor(() => expect(cancelled).toHaveBeenCalledWith(false));
  expect(api.configDelete).not.toHaveBeenCalled();
});

const BACKUPS = [
  { id: "fake-backup-old", ms: Date.UTC(2026, 0, 2, 3, 4, 5), bytes: 120 },
  { id: "fake-backup-new", ms: Date.UTC(2026, 5, 6, 7, 8, 9), bytes: 4096 },
];

async function backups() {
  const form: FormRequest = { kind: "backups", itemId: "cfg-12" };
  const onDone = await renderForm(form, overview([], { items: ITEMS }));
  await waitFor(() => expect(api.configBackups).toHaveBeenCalledWith("cfg-12"));
  return onDone;
}

test("backups_list_and_restore", async () => {
  api.configBackups.mockResolvedValue(BACKUPS);
  await backups();
  const restores = await screen.findAllByRole("button", { name: /^Review restore/ });
  expect(restores).toHaveLength(2);
  fireEvent.click(restores[0]);
  await waitFor(() => expect(api.configRestore).toHaveBeenCalledWith("cfg-12", "fake-backup-new"));
  await findReviewDialog();

  fresh();
  api.configBackups.mockResolvedValue(BACKUPS);
  await backups();
  fireEvent.click((await screen.findAllByRole("button", { name: /^Review restore/ }))[1]);
  await waitFor(() => expect(api.configRestore).toHaveBeenCalledWith("cfg-12", "fake-backup-old"));

  fresh();
  api.configBackups.mockResolvedValue(BACKUPS);
  await backups();
  const forget = await screen.findByRole("button", { name: /^Delete backups/ });
  fireEvent.click(forget);
  const confirm = await waitFor(() => {
    const found = screen.getAllByRole("button", { name: /^Delete/ }).filter((b) => b !== forget);
    expect(found).toHaveLength(1);
    return found[0];
  });
  const cancel = screen.getAllByRole("button", { name: "Cancel" }).at(-1) as HTMLElement;
  expect(before(cancel, confirm)).toBe(true);
  expect(api.configForgetBackups).not.toHaveBeenCalled();
  fireEvent.click(confirm);
  await waitFor(() => expect(api.configForgetBackups).toHaveBeenCalledWith("cfg-12"));
  expect(api.configRestore).not.toHaveBeenCalled();
});
