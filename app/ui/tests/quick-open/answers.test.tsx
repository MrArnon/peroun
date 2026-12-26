import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { FileMatch, FileMatches } from "../../src/api";
import * as api from "../../src/api";
import { marked } from "../../src/quickopen/parse";
import QuickOpen from "../../src/quickopen/QuickOpen";
import type { QuickOpenProps } from "../../src/quickopen/QuickOpenSlot";

vi.mock("../../src/api");

const FOLDER = "/fake/app";

const file = (path: string): FileMatch => ({ path, kind: "file" });
const answer = (files: FileMatch[], truncated = false): FileMatches => ({
  files,
  truncated,
  repo: true,
});

function mount(over: Partial<QuickOpenProps> = {}) {
  const p: QuickOpenProps = {
    open: true,
    folder: FOLDER,
    recent: [],
    openFile: vi.fn(),
    onClose: vi.fn(),
    ...over,
  };
  render(<QuickOpen {...p} />);
  return { ...p, field: screen.getByRole("combobox") };
}

const type = (field: HTMLElement, text: string) =>
  fireEvent.change(field, { target: { value: text } });

async function wait(ms: number) {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
}

const options = () => within(screen.getByRole("listbox")).queryAllByRole("option");

beforeEach(() => {
  vi.useFakeTimers();
  vi.mocked(api.workspaceFiles).mockReset();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

test("keeps_the_last_answer_while_typing", async () => {
  vi.mocked(api.workspaceFiles).mockResolvedValueOnce(answer([file("src/beta.ts")]));
  vi.mocked(api.workspaceFiles).mockReturnValueOnce(new Promise(() => {}));
  const { field, openFile } = mount();
  type(field, "bet");
  await wait(80);
  type(field, "beta");
  await wait(10);
  expect(options()).toHaveLength(1);
  expect(screen.getByRole("status")).toHaveTextContent("1 file");
  fireEvent.keyDown(field, { key: "Enter" });
  expect(openFile).toHaveBeenCalledWith(`${FOLDER}/src/beta.ts`, { edit: true });
});

test("truncated_note_is_announced", async () => {
  vi.mocked(api.workspaceFiles).mockResolvedValue(answer([file("src/beta.ts")], true));
  const { field } = mount();
  type(field, "bet");
  await wait(80);
  const note = screen.getByText("Showing 50; type more to narrow");
  expect(note.closest('[role="status"]')).not.toBeNull();
});

test("a_failed_listing_is_not_no_match", async () => {
  vi.mocked(api.workspaceFiles).mockRejectedValue(new Error("fake listing refused"));
  const { field } = mount();
  type(field, "bet");
  await wait(80);
  const status = screen.getByRole("status");
  expect(status).toHaveTextContent("Could not list files");
  expect(status).toHaveTextContent("fake listing refused");
  expect(screen.queryByText("No files match")).toBeNull();
});

test("recent_folders_split_on_a_segment_boundary", () => {
  mount({ recent: ["/fake/app-ui/src/x.ts", `${FOLDER}/src/y.ts`, `${FOLDER}/z.ts`] });
  const rows = options();
  expect(rows[0]).toHaveTextContent("/fake/app-ui/src");
  expect(rows[1]).toHaveAccessibleName("y.ts, src");
  expect(rows[2]).toHaveAccessibleName("z.ts");
});

test("repeated_recent_paths_show_once", () => {
  const errors = vi.spyOn(console, "error").mockImplementation(() => {});
  mount({ recent: [`${FOLDER}/a.ts`, `${FOLDER}/a.ts`, `${FOLDER}/b.ts`] });
  expect(options()).toHaveLength(2);
  expect(errors).not.toHaveBeenCalled();
  errors.mockRestore();
});

test("marks_survive_case_folding_that_changes_length", async () => {
  expect(marked("\u0130stanbul.ts", "st")).toEqual([1, 2]);
  expect(marked("a\u{1D400}b", "\u{1D400}b")).toEqual([1, 2, 3]);
  expect(marked("abc", "ad")).toEqual([]);
  vi.mocked(api.workspaceFiles).mockResolvedValue(answer([file("src/\u0130stanbul.ts")]));
  const { field } = mount();
  type(field, "st");
  await wait(80);
  const marks = [...options()[0].querySelectorAll("mark")].map((m) => m.textContent);
  expect(marks).toEqual(["st"]);
});
