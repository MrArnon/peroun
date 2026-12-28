import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { mockVirtuoso } from "../helpers/virtuoso";
import {
  addComment,
  agentCalls,
  answerWith,
  bar,
  cards,
  installClipboard,
  MAIN,
  mount,
  repoFile,
  resetMocks,
  reviewBar,
  sessionIn,
} from "./support";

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
let clipboard: ReturnType<typeof installClipboard>;

beforeEach(() => {
  resetMocks();
  virtuoso.setRange(0, 999);
  clipboard = installClipboard();
});

afterEach(cleanup);

async function openMenu() {
  fireEvent.click(within(await bar()).getByRole("button", { name: /^Send to session/ }));
}

function setup() {
  const file = repoFile();
  answerWith(file, MAIN);
  const cwd = file.repo?.cwd ?? "";
  const listed = [sessionIn(cwd, 1), sessionIn(cwd, 2), sessionIn(`${cwd}/src`, 3)];
  return { file, listed };
}

test("session_menu_lists_folder_sessions", async () => {
  const { file, listed } = setup();
  const reviewSessions = vi.fn(() => listed);
  await mount(file, { reviewSessions });
  await addComment("bravo", "fake menu note");
  await openMenu();
  const menu = await screen.findByRole("menu");
  expect(reviewSessions).toHaveBeenCalledWith(file.path);
  const items = within(menu)
    .getAllByRole("menuitem")
    .filter((item) => /Fake session/.test(item.textContent ?? ""));
  expect(items.map((item) => item.textContent?.match(/Fake session \d/)?.[0])).toEqual([
    "Fake session 1",
    "Fake session 2",
    "Fake session 3",
  ]);
  items.forEach((item, i) => {
    expect(item.textContent).toContain(`fake-agent-${i + 1}`);
  });
});

test("send_fills_the_draft_and_sends_nothing", async () => {
  const { file, listed } = setup();
  const sendToSession = vi.fn();
  await mount(file, { sendToSession, reviewSessions: () => listed });
  await addComment("bravo", "fake send note");
  await openMenu();
  const menu = await screen.findByRole("menu");
  const third = within(menu)
    .getAllByRole("menuitem")
    .find((item) => (item.textContent ?? "").includes("Fake session 3"));
  fireEvent.click(third as HTMLElement);

  await waitFor(() => expect(sendToSession).toHaveBeenCalledTimes(1));
  expect(sendToSession).toHaveBeenCalledWith(
    "fake-session-3",
    ["Review of alpha.txt:", "", "@alpha.txt#L2", "> bravo", "fake send note"].join("\n"),
  );
  await waitFor(() => expect(cards()).toHaveLength(0));
  expect(reviewBar()).toBeNull();
  expect(agentCalls()).toEqual([]);
  expect(clipboard).not.toHaveBeenCalled();
});

test("no_session_offers_copy", async () => {
  const { file } = setup();
  const sendToSession = vi.fn();
  await mount(file, { sendToSession, reviewSessions: () => [] });
  await addComment("bravo", "fake copy note");
  await openMenu();
  const line = await screen.findByText("No open session works in this folder");
  const menu = line.closest<HTMLElement>('[role="menu"]');
  const scope = menu ?? document.body;
  const copies = [
    ...within(scope).queryAllByRole("menuitem", { name: "Copy" }),
    ...within(scope).queryAllByRole("button", { name: "Copy" }),
  ];
  expect(copies.length).toBeGreaterThan(0);
  fireEvent.click(copies[0]);
  await waitFor(() => expect(clipboard).toHaveBeenCalledTimes(1));
  expect(clipboard).toHaveBeenCalledWith(
    ["Review of src/alpha.txt:", "", "@src/alpha.txt#L2", "> bravo", "fake copy note"].join("\n"),
  );
  expect(sendToSession).not.toHaveBeenCalled();
  expect(agentCalls()).toEqual([]);
});
