import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as editorApi from "../../src/editor/editorApi";
import { inlineStarts } from "../../src/viewer/code/changes/InlineDiff";
import { reviewAsk } from "../../src/viewer/review/guards";
import { REVIEW_TEXT_MAX, REVIEW_TOO_LONG } from "../../src/viewer/review/limits";
import { reviewStoreCount } from "../../src/viewer/review/store";
import * as viewerApi from "../../src/viewer/viewerApi";
import {
  addComment,
  answerFixture,
  answerWith,
  bar,
  cards,
  changeButtons,
  copyReview,
  flush,
  focusLine,
  installClipboard,
  isOff,
  key,
  MAIN,
  mount,
  type Outcome,
  repoFile,
  resetMocks,
  sessionIn,
  submit,
  tooltipOf,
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
});

afterEach(cleanup);

const AFTER = { hash: "fake-hash-after-reject", bytes: 40, modifiedMs: 2_000 };
const revert = () => vi.mocked(viewerApi.viewerChangeRevert);
const stops = () => [...document.querySelectorAll<HTMLElement>('[data-rv][tabindex="0"]')];

async function threeView(over: Parameters<typeof mount>[1] = {}) {
  const file = repoFile("three.txt", "three.txt");
  answerFixture(file, "three");
  await mount(file, over);
  return { file, rejects: await changeButtons("Reject", 3) };
}

test("a_second_reject_waits_for_the_first_and_keeps_its_undo", async () => {
  const { file, rejects } = await threeView();
  let answer: (o: Outcome) => void = () => {};
  revert().mockReturnValue(new Promise<Outcome>((resolve) => (answer = resolve)));
  fireEvent.click(rejects[1]);
  await waitFor(() => expect(revert()).toHaveBeenCalledTimes(1));
  for (const button of await changeButtons("Reject", 3)) expect(isOff(button)).toBe(true);
  fireEvent.click(rejects[1]);
  key(focusLine(10), "r");
  await flush();
  expect(revert()).toHaveBeenCalledTimes(1);

  answerFixture(file, "three", { hash: "fake-hash-after-reject" });
  await act(async () => answer({ kind: "reverted", base: AFTER, before: "fake before\n" }));
  expect(await screen.findByRole("button", { name: "Undo" })).toBeInTheDocument();
  await waitFor(async () => {
    for (const button of await changeButtons("Reject", 3)) expect(isOff(button)).toBe(false);
  });

  revert().mockResolvedValue({ kind: "changed" });
  fireEvent.click((await changeButtons("Reject", 3))[0]);
  expect(await screen.findByText("The file changed; look again")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Undo" })).toBeInTheDocument();
});

test("a_reject_with_no_text_has_no_key_tooltip", async () => {
  const file = repoFile("three.txt", "three.txt");
  answerFixture(file, "three");
  vi.mocked(viewerApi.viewerText).mockReturnValue(new Promise(() => {}));
  await mount(file, { mode: "diff" });
  for (const button of await changeButtons("Reject", 3)) {
    expect(isOff(button)).toBe(true);
    expect(tooltipOf(button)).toBe("");
  }
});

test("undo_that_is_not_saved_says_why", async () => {
  await threeView();
  revert().mockResolvedValue({ kind: "reverted", base: AFTER, before: "fake before\n" });
  vi.mocked(editorApi.editorSave).mockResolvedValue({
    kind: "invalid",
    problems: [{ path: "fake", message: "fake problem" }],
  });
  fireEvent.click((await changeButtons("Reject", 3))[0]);
  fireEvent.click(await screen.findByRole("button", { name: "Undo" }));
  expect(await screen.findByText("Not saved: fake problem")).toBeInTheDocument();
});

test("tab_lands_on_one_line_and_moves_with_focus", async () => {
  const file = repoFile();
  answerWith(file, MAIN);
  await mount(file);
  await waitFor(() => expect(stops()).toHaveLength(1));
  expect(stops()[0].getAttribute("data-rv")).toBe("o3");
  const line = focusLine(5);
  expect(line.getAttribute("tabindex")).toBe("0");
  expect(stops()).toEqual([line]);
});

test("go_to_line_and_next_change_focus_the_line", async () => {
  const file = repoFile();
  answerWith(file, MAIN);
  await mount(file);
  await waitFor(() => expect(stops()).toHaveLength(1));
  const view = document.querySelector(".code-view") as HTMLElement;
  fireEvent.keyDown(view, { key: "g", code: "KeyG", ctrlKey: true });
  const field = await screen.findByRole("textbox", { name: /^Line/ });
  fireEvent.change(field, { target: { value: "15" } });
  fireEvent.keyDown(field, { key: "Enter" });
  await waitFor(() => expect(document.activeElement?.getAttribute("data-rv")).toBe("n15"));

  fireEvent.keyDown(document.activeElement as HTMLElement, { key: "F7" });
  await waitFor(() => expect(document.activeElement?.getAttribute("data-rv")).toBe("o3"));
});

test("arrows_past_the_drawn_rows_are_left_to_the_list", async () => {
  const file = repoFile();
  answerWith(file, MAIN);
  await mount(file);
  const last = await waitFor(() => focusLine(21));
  expect(fireEvent.keyDown(last, { key: "ArrowDown" })).toBe(true);
  expect(fireEvent.keyDown(last, { key: "ArrowUp" })).toBe(false);
});

test("comments_inside_a_run_do_not_split_it", () => {
  const root = document.createElement("div");
  root.innerHTML = [
    '<div class="diff-line diff-ctx"></div>',
    '<div class="diff-line diff-del"></div>',
    '<div class="code-review-place"></div>',
    '<div class="diff-line diff-add"></div>',
    '<div class="diff-line diff-ctx"></div>',
    '<div class="diff-line diff-add"></div>',
  ].join("");
  expect(inlineStarts(root)).toHaveLength(2);
});

async function menuView(listed: ReturnType<typeof sessionIn>[]) {
  const file = repoFile();
  answerWith(file, MAIN);
  await mount(file, { reviewSessions: () => listed });
  await addComment("bravo", "fake menu note");
  const button = within(await bar()).getByRole("button", { name: /^Send to session/ });
  fireEvent.click(button);
  return { button, menu: await screen.findByRole("menu") };
}

test("the_session_menu_moves_and_closes_as_a_menu", async () => {
  const cwd = "/fake/elsewhere";
  const { button, menu } = await menuView([1, 2, 3].map((n) => sessionIn(cwd, n)));
  const items = within(menu).getAllByRole("menuitem");
  expect(document.activeElement).toBe(items[0]);
  fireEvent.keyDown(items[0], { key: "ArrowDown" });
  expect(document.activeElement).toBe(items[1]);
  fireEvent.keyDown(items[1], { key: "End" });
  expect(document.activeElement).toBe(items[2]);
  fireEvent.keyDown(items[2], { key: "Home" });
  expect(document.activeElement).toBe(items[0]);
  fireEvent.keyDown(items[0], { key: "Escape" });
  await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
  expect(document.activeElement).toBe(button);

  fireEvent.click(button);
  await screen.findByRole("menu");
  fireEvent.pointerDown(document.body);
  await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
});

test("the_no_session_line_sits_outside_the_menu", async () => {
  const { menu } = await menuView([]);
  expect(menu.querySelector("p")).toBeNull();
  expect(within(menu).getByRole("menuitem", { name: "Copy" })).toBeInTheDocument();
  expect(screen.getByText("No open session works in this folder")).toBeInTheDocument();
});

test("a_failed_copy_says_so", async () => {
  const writeText = installClipboard();
  writeText.mockRejectedValue(new Error("fake denied"));
  const file = repoFile();
  answerWith(file, MAIN);
  await mount(file);
  await addComment("bravo", "fake copy note");
  fireEvent.click(within(await bar()).getByRole("button", { name: "Copy" }));
  expect(await screen.findByText("Could not copy the review")).toBeInTheDocument();
});

test("closed_views_drop_their_review_stores", async () => {
  const before = reviewStoreCount();
  for (let i = 0; i < 4; i++) {
    const file = repoFile();
    answerWith(file, MAIN);
    await mount(file);
    await flush();
    cleanup();
  }
  expect(reviewStoreCount()).toBeLessThanOrEqual(before + 1);
});

test("a_second_view_of_the_file_keeps_the_first_views_check", async () => {
  const file = repoFile();
  answerWith(file, MAIN);
  await mount(file);
  await addComment("bravo", "fake kept note");
  await waitFor(() => expect(reviewAsk(file.path)).not.toBeNull());
  const twin = { ...file, id: `${file.id}-twin` };
  const second = document.createElement("div");
  document.body.append(second);
  const { render } = await import("@testing-library/react");
  const CodeView = (await import("../../src/viewer/code/CodeView")).default;
  const { viewProps } = await import("../code-review/support");
  render(<CodeView {...(viewProps(twin) as Parameters<typeof CodeView>[0])} />, {
    container: second,
  });
  const accepts = await waitFor(() => {
    const found = within(second).getAllByRole("button", { name: /^Accept change\b/ });
    expect(found.length).toBeGreaterThan(0);
    return found;
  });
  fireEvent.click(accepts[0]);
  await flush();
  expect(reviewAsk(file.path)).not.toBeNull();
});

test("send_checks_the_length_of_the_text_it_sends", async () => {
  const writeText = installClipboard();
  const file = repoFile();
  answerWith(file, MAIN);
  const sendToSession = vi.fn();
  const away = sessionIn("/fake/elsewhere", 1);
  await mount(file, { sendToSession, reviewSessions: () => [away] });
  const lines = [
    "alpha",
    "bravo",
    ...Array.from({ length: 9 }, (_, i) => `filler ${i + 3}`),
    ...Array.from({ length: 5 }, (_, i) => `tail ${i + 15}`),
  ];
  for (const line of lines) await addComment(line, "n".repeat(4_000));
  await addComment("tail 20", "x");
  const copied = new TextEncoder().encode(await copyReview(writeText)).length;
  const room = REVIEW_TEXT_MAX - 20 - copied;
  expect(room).toBeGreaterThan(0);
  const last = cards().find((c) => within(c).queryByText("x") !== null) as HTMLElement;
  fireEvent.click(within(last).getByRole("button", { name: "Edit" }));
  const form = await screen.findByRole("form");
  write(form, `x${"m".repeat(room)}`);
  submit(form);
  await waitFor(() => expect(screen.queryByRole("form")).toBeNull());

  const button = within(await bar()).getByRole("button", { name: /^Send to session/ });
  expect(isOff(button)).toBe(false);
  fireEvent.click(button);
  fireEvent.click(within(await screen.findByRole("menu")).getByRole("menuitem"));
  expect(await screen.findByText(REVIEW_TOO_LONG)).toBeInTheDocument();
  expect(sendToSession).not.toHaveBeenCalled();
});
