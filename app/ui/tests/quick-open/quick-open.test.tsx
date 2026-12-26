import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { FileMatch, FileMatches } from "../../src/api";
import * as api from "../../src/api";
import { parse, QUICK_OPEN_DELAY_MS } from "../../src/quickopen/parse";
import QuickOpen from "../../src/quickopen/QuickOpen";
import type { QuickOpenProps } from "../../src/quickopen/QuickOpenSlot";

vi.mock("../../src/api");

const FOLDER = "/fake/repo";

const file = (path: string): FileMatch => ({ path, kind: "file" });
const folder = (path: string): FileMatch => ({ path, kind: "folder" });
const answer = (files: FileMatch[], truncated = false): FileMatches => ({
  files,
  truncated,
  repo: true,
});

function deferred() {
  let resolve: (v: FileMatches) => void = () => {};
  const promise = new Promise<FileMatches>((r) => {
    resolve = r;
  });
  return { promise, resolve };
}

function props(over: Partial<QuickOpenProps> = {}): QuickOpenProps {
  return {
    open: true,
    folder: FOLDER,
    recent: [],
    openFile: vi.fn(),
    onClose: vi.fn(),
    ...over,
  };
}

function mount(over: Partial<QuickOpenProps> = {}) {
  const p = props(over);
  const view = render(<QuickOpen {...p} />);
  const dialog = screen.getByRole("dialog", { name: "Quick open" });
  const field = within(dialog).getByRole("combobox");
  return { ...p, ...view, dialog, field };
}

function type(field: HTMLElement, text: string) {
  fireEvent.change(field, { target: { value: text } });
}

async function wait(ms: number) {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
}

function options() {
  return within(screen.getByRole("listbox")).queryAllByRole("option");
}

function press(field: HTMLElement, key: string, mods: { ctrlKey?: boolean } = {}) {
  fireEvent.keyDown(field, { key, ...mods });
}

function Host({ show, p }: { show: boolean; p: QuickOpenProps }) {
  return (
    <>
      <button type="button">Fake origin</button>
      {show && <QuickOpen {...p} />}
    </>
  );
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.mocked(api.workspaceFiles).mockReset();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

test("asks_workspace_files_after_a_pause", async () => {
  expect(QUICK_OPEN_DELAY_MS).toBe(80);
  vi.mocked(api.workspaceFiles).mockResolvedValue(
    answer([file("src/beta.ts"), folder("src/bet"), file("docs/bet.md")]),
  );
  const { field } = mount();
  type(field, "b");
  await wait(20);
  type(field, "be");
  await wait(20);
  type(field, "bet");
  await wait(79);
  expect(api.workspaceFiles).not.toHaveBeenCalled();
  await wait(1);
  expect(api.workspaceFiles).toHaveBeenCalledTimes(1);
  expect(api.workspaceFiles).toHaveBeenCalledWith(FOLDER, "bet", 50);
  await wait(0);
  const rows = options();
  expect(rows).toHaveLength(2);
  expect(rows[0]).toHaveAccessibleName(/beta\.ts/);
  expect(rows[0]).toHaveTextContent("src");
  expect(rows[1]).toHaveAccessibleName(/bet\.md/);
  expect(rows[1]).toHaveTextContent("docs");
  await wait(500);
  expect(api.workspaceFiles).toHaveBeenCalledTimes(1);
});

test("late_answers_are_dropped", async () => {
  const first = deferred();
  const second = deferred();
  vi.mocked(api.workspaceFiles)
    .mockReturnValueOnce(first.promise)
    .mockReturnValueOnce(second.promise);
  const { field } = mount();
  type(field, "be");
  await wait(80);
  type(field, "bet");
  await wait(80);
  expect(api.workspaceFiles).toHaveBeenCalledTimes(2);
  expect(api.workspaceFiles).toHaveBeenLastCalledWith(FOLDER, "bet", 50);
  await act(async () => {
    second.resolve(answer([file("src/beta.ts")]));
  });
  expect(options()).toHaveLength(1);
  await act(async () => {
    first.resolve(answer([file("src/bear.ts"), file("src/bell.ts")]));
  });
  const rows = options();
  expect(rows).toHaveLength(1);
  expect(rows[0]).toHaveAccessibleName(/beta\.ts/);
  expect(screen.queryByText(/bear\.ts|bell\.ts/)).toBeNull();
});

test("keys_move_and_open_for_editing", async () => {
  vi.mocked(api.workspaceFiles).mockResolvedValue(
    answer([file("docs/bet.md"), folder("src"), file("src/beta.ts")]),
  );
  const { field, openFile, onClose } = mount();
  type(field, "bet");
  await wait(80);
  expect(options()).toHaveLength(2);
  press(field, "ArrowDown");
  press(field, "Enter");
  expect(openFile).toHaveBeenCalledTimes(1);
  expect(openFile).toHaveBeenCalledWith(`${FOLDER}/src/beta.ts`, { edit: true });
  expect(onClose).toHaveBeenCalled();
});

test("mod_enter_opens_to_the_side", async () => {
  vi.mocked(api.workspaceFiles).mockResolvedValue(answer([file("src/beta.ts")]));
  const { field, openFile, onClose } = mount();
  type(field, "bet");
  await wait(80);
  press(field, "Enter", { ctrlKey: true });
  expect(openFile).toHaveBeenCalledTimes(1);
  expect(openFile).toHaveBeenCalledWith(`${FOLDER}/src/beta.ts`, { edit: true, side: true });
  expect(onClose).toHaveBeenCalled();
});

test("name_colon_line", async () => {
  expect(parse("beta.ts:42:7")).toEqual({ query: "beta.ts", line: 42, column: 7 });
  expect(parse("beta.ts:42")).toEqual({ query: "beta.ts", line: 42, column: null });
  expect(parse("beta.ts")).toEqual({ query: "beta.ts", line: null, column: null });
  expect(parse("a:")).toEqual({ query: "a:", line: null, column: null });

  vi.mocked(api.workspaceFiles).mockResolvedValue(answer([file("src/beta.ts")]));
  const { field, openFile } = mount();
  type(field, "beta.ts:42:7");
  await wait(80);
  expect(api.workspaceFiles).toHaveBeenCalledWith(FOLDER, "beta.ts", 50);
  expect(options()).toHaveLength(1);
  press(field, "Enter");
  expect(openFile).toHaveBeenCalledWith(`${FOLDER}/src/beta.ts`, {
    edit: true,
    line: 42,
    column: 7,
  });
});

test("empty_field_shows_recent", async () => {
  const recent = ["/fake/repo/src/gamma.ts", "/fake/repo/docs/delta.md", "/fake/repo/eps.ts"];
  mount({ recent });
  await wait(200);
  expect(api.workspaceFiles).not.toHaveBeenCalled();
  const rows = options();
  expect(rows).toHaveLength(3);
  expect(rows[0]).toHaveAccessibleName(/gamma\.ts/);
  expect(rows[1]).toHaveAccessibleName(/delta\.md/);
  expect(rows[2]).toHaveAccessibleName(/eps\.ts/);
  cleanup();

  const many = Array.from({ length: 25 }, (_, i) => `/fake/repo/src/fake-${i}.ts`);
  mount({ recent: many });
  await wait(200);
  const shown = options();
  expect(shown).toHaveLength(20);
  expect(shown[0]).toHaveAccessibleName(/fake-0\.ts/);
  expect(shown[19]).toHaveAccessibleName(/fake-19\.ts/);
  expect(api.workspaceFiles).not.toHaveBeenCalled();
});

test("notes", async () => {
  vi.mocked(api.workspaceFiles).mockResolvedValueOnce(answer([file("src/beta.ts")], true));
  const first = mount();
  type(first.field, "bet");
  await wait(80);
  expect(screen.getByText("Showing 50; type more to narrow")).toBeInTheDocument();
  cleanup();

  vi.mocked(api.workspaceFiles).mockResolvedValueOnce(answer([]));
  const second = mount();
  type(second.field, "zzz");
  await wait(80);
  expect(screen.getByText("No files match")).toBeInTheDocument();
  expect(screen.queryByText("Showing 50; type more to narrow")).toBeNull();
  cleanup();

  vi.mocked(api.workspaceFiles).mockReset();
  mount({ folder: null });
  expect(screen.getByText("Open a session or a repository first")).toBeInTheDocument();
  await wait(200);
  expect(api.workspaceFiles).not.toHaveBeenCalled();
});

test("escape_returns_focus", async () => {
  const p = props();
  const view = render(<Host show={false} p={p} />);
  const origin = screen.getByRole("button", { name: "Fake origin" });
  act(() => origin.focus());
  expect(origin).toHaveFocus();
  view.rerender(<Host show p={p} />);
  await wait(0);
  const field = within(screen.getByRole("dialog", { name: "Quick open" })).getByRole("combobox");
  expect(field).toHaveFocus();
  press(field, "Escape");
  expect(p.onClose).toHaveBeenCalled();
  expect(p.openFile).not.toHaveBeenCalled();
  view.rerender(<Host show={false} p={p} />);
  await wait(0);
  expect(origin).toHaveFocus();
});

test("combobox_roles", async () => {
  vi.mocked(api.workspaceFiles).mockResolvedValue(
    answer([file("src/alpha.ts"), file("src/beta.ts"), file("src/gamma.ts")]),
  );
  const { field } = mount();
  type(field, "a");
  await wait(80);
  const list = screen.getByRole("listbox");
  expect(field).toHaveAttribute("aria-controls", list.id);
  expect(list.id).not.toBe("");
  const rows = options();
  expect(rows).toHaveLength(3);
  expect(field).toHaveAttribute("aria-activedescendant", rows[0].id);
  expect(rows[0]).toHaveAttribute("aria-selected", "true");
  press(field, "ArrowDown");
  expect(field).toHaveAttribute("aria-activedescendant", rows[1].id);
  expect(rows[1]).toHaveAttribute("aria-selected", "true");
  expect(document.getElementById(rows[1].id)).toBe(rows[1]);
  press(field, "ArrowDown");
  press(field, "ArrowDown");
  expect(field).toHaveAttribute("aria-activedescendant", rows[0].id);
  press(field, "ArrowUp");
  expect(field).toHaveAttribute("aria-activedescendant", rows[2].id);
  expect(screen.getAllByRole("status").length).toBeGreaterThan(0);
});
