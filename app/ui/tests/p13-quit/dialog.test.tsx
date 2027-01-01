import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia } from "../theme/harness";
import { resetApi } from "../workspace/helpers";
import { KEEP, loadQuitDialog, p13Api, type Ref, ref, title } from "./helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");
const QuitDialog = await loadQuitDialog();

beforeEach(() => {
  resetApi();
  p13Api();
  localStorage.clear();
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const show = async (sessions: Ref[]) => {
  const onKeep = vi.fn();
  const onQuit = vi.fn();
  render(<QuitDialog sessions={sessions} onKeep={onKeep} onQuit={onQuit} />);
  const dialog = await screen.findByRole("alertdialog", { name: title(sessions.length) });
  return { dialog, onKeep, onQuit };
};

const itemOf = (dialog: HTMLElement, name: string) => {
  const item = within(dialog)
    .getAllByRole("listitem")
    .find((li) => li.textContent?.includes(name));
  if (!item) throw new Error(`no list item for ${name}`);
  return item;
};

test("names_are_capped_at_five", async () => {
  const sessions = [1, 2, 3, 4, 5, 6, 7].map((i) => ref(i));
  const { dialog } = await show(sessions);
  for (const i of [1, 2, 3, 4, 5]) {
    expect(dialog.textContent).toMatch(new RegExp(`Fake session ${i}\\b`));
  }
  for (const i of [6, 7]) {
    expect(dialog.textContent).not.toMatch(new RegExp(`Fake session ${i}\\b`));
  }
  const named = within(dialog)
    .getAllByRole("listitem")
    .filter((li) => /Fake session \d/.test(li.textContent ?? ""));
  expect(named).toHaveLength(5);
  expect(dialog).toHaveTextContent(/and 2 more/);
  expect(dialog).not.toHaveTextContent(/and \d+ more.*and \d+ more/);
});

test("states_are_named", async () => {
  const at = new Date(2027, 0, 1, 14, 6).getTime();
  const { dialog } = await show([ref(1, "working"), ref(2, "waiting"), ref(3, "continue", at)]);
  expect(itemOf(dialog, "Fake session 1")).toHaveTextContent(/working/);
  expect(itemOf(dialog, "Fake session 2")).toHaveTextContent(/needs you/);
  expect(itemOf(dialog, "Fake session 3")).toHaveTextContent(/continues at 14:06/);
  expect(itemOf(dialog, "Fake session 1")).not.toHaveTextContent(/needs you|continues/);
  expect(itemOf(dialog, "Fake session 2")).not.toHaveTextContent(/working|continues/);
  expect(dialog).not.toHaveTextContent(/and \d+ more/);
});

test("one_session_reads_singular", async () => {
  const { dialog, onKeep, onQuit } = await show([ref(1)]);
  expect(screen.queryByRole("alertdialog", { name: title(2) })).toBeNull();
  expect(screen.queryByText(/1 sessions/)).toBeNull();
  const keep = within(dialog).getByRole("button", { name: KEEP });
  expect(keep).toHaveFocus();
  fireEvent.click(within(dialog).getByRole("button", { name: "Quit" }));
  expect(onQuit).toHaveBeenCalledTimes(1);
  expect(onKeep).not.toHaveBeenCalled();
});
