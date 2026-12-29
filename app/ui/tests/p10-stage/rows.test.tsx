import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as scm from "../../src/changes/scmApi";
import {
  ALL,
  CWD,
  changed,
  changes,
  choose,
  entry,
  findRow,
  findShowButton,
  hasAction,
  menuItems,
  mount,
  resetMocks,
  STAGED,
  settle,
  state,
  status,
  UNSTAGED,
} from "./helpers";

vi.mock("../../src/api", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/api")>()),
  gitChanges: vi.fn(),
  gitFileDiff: vi.fn(),
  resolvePath: vi.fn(),
  openPath: vi.fn(),
  editorDirty: vi.fn(() => Promise.resolve()),
  editorExit: vi.fn(() => Promise.resolve()),
}));

vi.mock("../../src/editor/editorApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/editor/editorApi")>()),
  gitStatus: vi.fn(),
  gitFileDiffSide: vi.fn(),
}));

vi.mock("../../src/changes/scmApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/changes/scmApi")>()),
  gitStage: vi.fn(),
  gitUnstage: vi.fn(),
  gitDiscard: vi.fn(),
  gitStageHunk: vi.fn(),
  gitUnstageHunk: vi.fn(),
  gitDiscardHunk: vi.fn(),
}));

beforeEach(() => resetMocks());
afterEach(() => cleanup());

const STAGE = /^Stage\b(?! all| hunk)/;
const UNSTAGE = /^Unstage\b(?! all| hunk)/;
const DISCARD = /^Discard\b(?! all| hunk)/;
const RESOLVE = /resolved/i;
const M_STAGE = /^Stage/;
const M_UNSTAGE = /^Unstage/;
const M_DISCARD = /^Discard/;

function mixed() {
  state.changes = changes([changed("beta.ts"), changed("delta.ts")]);
  state.status = status([
    entry("beta.ts", { staged: "modified", unstaged: "modified" }),
    entry("gamma.ts", { untracked: true }),
    entry("delta.ts", { staged: "modified" }),
  ]);
}

test("rows_offer_the_actions_their_side_allows", async () => {
  mixed();
  mount();

  await choose(UNSTAGED);
  const beta = await findRow("beta.ts");
  expect(hasAction(beta, STAGE)).toBe(true);
  expect(hasAction(beta, DISCARD)).toBe(true);
  expect(hasAction(beta, UNSTAGE)).toBe(false);
  const gamma = await findRow("gamma.ts");
  expect(hasAction(gamma, STAGE)).toBe(true);
  expect(hasAction(gamma, DISCARD)).toBe(true);
  expect(hasAction(gamma, UNSTAGE)).toBe(false);

  fireEvent.click(within(beta).getByRole("button", { name: STAGE }));
  await waitFor(() => expect(scm.gitStage).toHaveBeenCalledWith(CWD, ["beta.ts"]));
  await settle();
  fireEvent.click(within(await findRow("gamma.ts")).getByRole("button", { name: DISCARD }));
  await waitFor(() => expect(scm.gitDiscard).toHaveBeenCalledWith(CWD, ["gamma.ts"]));
  await settle();

  const names = (await menuItems(await findRow("beta.ts"))).map((i) => i.textContent ?? "");
  expect(names.some((n) => M_STAGE.test(n))).toBe(true);
  expect(names.some((n) => M_DISCARD.test(n))).toBe(true);
  expect(names.some((n) => M_UNSTAGE.test(n))).toBe(false);
  fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
  await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());

  await choose(STAGED);
  const staged = await findRow("delta.ts");
  expect(hasAction(staged, UNSTAGE)).toBe(true);
  expect(hasAction(staged, STAGE)).toBe(false);
  expect(hasAction(staged, DISCARD)).toBe(false);
  fireEvent.click(within(staged).getByRole("button", { name: UNSTAGE }));
  await waitFor(() => expect(scm.gitUnstage).toHaveBeenCalledWith(CWD, ["delta.ts"]));
  await settle();

  const stagedMenu = (await menuItems(await findRow("delta.ts"))).map((i) => i.textContent ?? "");
  expect(stagedMenu.some((n) => M_UNSTAGE.test(n))).toBe(true);
  expect(stagedMenu.some((n) => M_STAGE.test(n) || M_DISCARD.test(n))).toBe(false);
  fireEvent.click(
    within(screen.getByRole("menu"))
      .getAllByRole("menuitem")
      .find((i) => M_UNSTAGE.test(i.textContent ?? "")) as HTMLElement,
  );
  await waitFor(() => expect(scm.gitUnstage).toHaveBeenCalledTimes(2));
  expect(scm.gitUnstage).toHaveBeenLastCalledWith(CWD, ["delta.ts"]);
  await settle();

  await choose(ALL);
  const both = await findRow("beta.ts");
  expect(hasAction(both, STAGE)).toBe(true);
  expect(hasAction(both, UNSTAGE)).toBe(true);
  expect(hasAction(both, DISCARD)).toBe(true);
  const onlyStaged = await findRow("delta.ts");
  expect(hasAction(onlyStaged, UNSTAGE)).toBe(true);
  expect(hasAction(onlyStaged, STAGE)).toBe(false);
  expect(hasAction(onlyStaged, DISCARD)).toBe(false);
});

test("conflicted_rows_offer_mark_as_resolved_only", async () => {
  state.changes = changes([changed("conflict.ts")]);
  state.status = status([entry("conflict.ts", { conflicted: true })]);
  mount();

  for (const side of [UNSTAGED, STAGED]) {
    await choose(side);
    const row = await findRow("conflict.ts");
    const resolve = within(row).getAllByRole("button", { name: RESOLVE });
    expect(resolve).toHaveLength(1);
    expect(resolve[0]).toHaveAccessibleName(/conflict\.ts/);
    expect(hasAction(row, STAGE)).toBe(false);
    expect(hasAction(row, UNSTAGE)).toBe(false);
    expect(hasAction(row, DISCARD)).toBe(false);

    const items = (await menuItems(row)).map((i) => i.textContent ?? "");
    expect(items.some((n) => RESOLVE.test(n))).toBe(true);
    expect(items.some((n) => M_STAGE.test(n) || M_UNSTAGE.test(n) || M_DISCARD.test(n))).toBe(
      false,
    );
    fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());

    fireEvent.keyDown(await findShowButton("conflict.ts"), { key: "Delete" });
    fireEvent.keyDown(await findShowButton("conflict.ts"), { key: "u" });
    await settle();
    expect(scm.gitDiscard).not.toHaveBeenCalled();
    expect(scm.gitUnstage).not.toHaveBeenCalled();
  }

  vi.mocked(scm.gitStage).mockClear();
  await choose(UNSTAGED);
  fireEvent.click(within(await findRow("conflict.ts")).getByRole("button", { name: RESOLVE }));
  await waitFor(() => expect(scm.gitStage).toHaveBeenCalledWith(CWD, ["conflict.ts"]));
  await settle();
  expect(scm.gitDiscard).not.toHaveBeenCalled();
});

test("keys_stage_unstage_and_discard", async () => {
  mixed();
  mount();

  await choose(UNSTAGED);
  const hints = await menuItems(await findRow("beta.ts"));
  const stageItem = hints.find((i) => M_STAGE.test(i.textContent ?? "")) as HTMLElement;
  const discardItem = hints.find((i) => M_DISCARD.test(i.textContent ?? "")) as HTMLElement;
  expect(stageItem.textContent).toMatch(/S\s*$/);
  expect(discardItem.textContent).toMatch(/(⌫|Delete|Del)\s*$/);
  fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
  await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());

  fireEvent.keyDown(await findShowButton("beta.ts"), { key: "s" });
  await waitFor(() => expect(scm.gitStage).toHaveBeenCalledWith(CWD, ["beta.ts"]));
  await settle();
  fireEvent.keyDown(await findShowButton("gamma.ts"), { key: "Delete" });
  await waitFor(() => expect(scm.gitDiscard).toHaveBeenCalledWith(CWD, ["gamma.ts"]));
  await settle();
  fireEvent.keyDown(await findShowButton("beta.ts"), { key: "u" });
  await settle();
  expect(scm.gitUnstage).not.toHaveBeenCalled();

  await choose(STAGED);
  const unstageItem = (await menuItems(await findRow("delta.ts"))).find((i) =>
    M_UNSTAGE.test(i.textContent ?? ""),
  ) as HTMLElement;
  expect(unstageItem.textContent).toMatch(/U\s*$/);
  fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
  await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());

  fireEvent.keyDown(await findShowButton("delta.ts"), { key: "u" });
  await waitFor(() => expect(scm.gitUnstage).toHaveBeenCalledWith(CWD, ["delta.ts"]));
  await settle();
  vi.mocked(scm.gitStage).mockClear();
  vi.mocked(scm.gitDiscard).mockClear();
  fireEvent.keyDown(await findShowButton("delta.ts"), { key: "s" });
  fireEvent.keyDown(await findShowButton("delta.ts"), { key: "Delete" });
  await settle();
  expect(scm.gitStage).not.toHaveBeenCalled();
  expect(scm.gitDiscard).not.toHaveBeenCalled();
});

test("row_buttons_are_siblings_not_nested", async () => {
  mixed();
  mount();
  for (const side of [UNSTAGED, STAGED, ALL]) {
    await choose(side);
    const path = side === STAGED ? "delta.ts" : "beta.ts";
    const row = await findRow(path);
    expect(row.tagName).toBe("LI");
    expect(row.closest("ul, ol")).not.toBeNull();
    const buttons = within(row).getAllByRole("button");
    expect(buttons.length).toBeGreaterThan(1);
    expect(buttons[0]).toBe(await findShowButton(path));
    for (const b of buttons) {
      expect(b.querySelector("button")).toBeNull();
      expect(b.parentElement?.closest("button")).toBeNull();
      expect(b.tabIndex).toBeGreaterThanOrEqual(0);
    }
    expect(document.querySelectorAll("button button")).toHaveLength(0);
  }
});

test("button_names_include_the_file", async () => {
  state.changes = changes([changed("beta.ts")]);
  state.status = status([
    entry("beta.ts", { staged: "modified", unstaged: "modified" }),
    entry("src/nested.ts", { unstaged: "modified" }),
  ]);
  mount();

  await choose(UNSTAGED);
  const beta = await findRow("beta.ts");
  expect(within(beta).getByRole("button", { name: "Stage beta.ts" })).toBeInTheDocument();
  expect(within(beta).getByRole("button", { name: "Discard beta.ts" })).toBeInTheDocument();
  const nested = await findRow("src/nested.ts");
  expect(
    within(nested).getByRole("button", { name: /^Stage (src\/)?nested\.ts$/ }),
  ).toBeInTheDocument();

  await choose(STAGED);
  expect(
    within(await findRow("beta.ts")).getByRole("button", { name: "Unstage beta.ts" }),
  ).toBeInTheDocument();

  for (const name of ["Stage beta.ts", "Discard beta.ts"]) {
    await choose(UNSTAGED);
    const button = within(await findRow("beta.ts")).getByRole("button", { name });
    expect(button.getAttribute("title") ?? "").toMatch(/^(Stage|Discard)\b/);
  }
});
