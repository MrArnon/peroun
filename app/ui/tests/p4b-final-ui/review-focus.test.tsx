import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { reviewAsk } from "../../src/viewer/review/guards";
import {
  addComment,
  answerWith,
  installClipboard,
  MAIN,
  mount,
  openComment,
  repoFile,
  resetMocks,
  textCell,
  write,
} from "../code-review/support";
import { mockVirtuoso } from "../helpers/virtuoso";

vi.mock("../../src/api", async (importOriginal) => {
  const actual = await importOriginal<Record<string, unknown>>();
  const out: Record<string, unknown> = { ...actual, gitFileDiff: vi.fn() };
  for (const [name, value] of Object.entries(actual)) {
    if (/^agent/.test(name) && typeof value === "function") out[name] = vi.fn();
  }
  return out;
});
vi.mock("../../src/viewer/viewerApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/viewerApi")>()),
  viewerText: vi.fn(),
  viewerStat: vi.fn(),
  gitFileDiffFull: vi.fn(),
  viewerChangeRevert: vi.fn(),
}));
vi.mock("../../src/editor/editorApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/editor/editorApi")>()),
  editorSave: vi.fn(),
}));
vi.mock("../../src/viewer/tokens/tokenize", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/tokens/tokenize")>()),
  tokenize: vi.fn((text: string) =>
    Promise.resolve(text.split("\n").map((t) => [{ text: t, type: null }])),
  ),
}));

const virtuoso = mockVirtuoso();

beforeEach(() => {
  resetMocks();
  virtuoso.setRange(0, 999);
  installClipboard();
});

afterEach(cleanup);

async function rowOf(text: string): Promise<HTMLElement> {
  const row = (await textCell(text)).closest<HTMLElement>("[data-rv]");
  if (!row) throw new Error(`no review row holds "${text}"`);
  return row;
}

async function closesBackToItsLine(name: string, close: (form: HTMLElement) => void) {
  const file = repoFile(name);
  answerWith(file, MAIN);
  await mount(file);
  const form = await openComment("bravo");
  write(form, "fake focus note");
  close(form);
  await waitFor(() => expect(screen.queryByRole("form")).toBeNull());
  const row = await rowOf("bravo");
  await waitFor(() => expect(document.activeElement).toBe(row));
}

test("adding_a_comment_returns_focus_to_its_line", async () => {
  await closesBackToItsLine("focus-add.txt", (form) =>
    fireEvent.click(within(form).getByRole("button", { name: "Add" })),
  );
});

test("cancelling_a_comment_returns_focus_to_its_line", async () => {
  await closesBackToItsLine("focus-cancel.txt", (form) =>
    fireEvent.click(within(form).getByRole("button", { name: "Cancel" })),
  );
});

test("escape_in_a_comment_returns_focus_to_its_line", async () => {
  await closesBackToItsLine("focus-escape.txt", (form) =>
    fireEvent.keyDown(within(form).getByRole("textbox"), { key: "Escape" }),
  );
});

test("the_discard_dialog_is_named_by_its_question", async () => {
  const file = repoFile("discard-name.txt");
  answerWith(file, MAIN);
  await mount(file);
  await addComment("bravo", "fake first note");
  await addComment("alpha", "fake second note");
  await waitFor(() => expect(reviewAsk(file.path)).not.toBeNull());
  act(() => {
    void reviewAsk(file.path)?.();
  });
  expect(
    await screen.findByRole("alertdialog", { name: "Discard 2 comments?" }),
  ).toBeInTheDocument();
});
