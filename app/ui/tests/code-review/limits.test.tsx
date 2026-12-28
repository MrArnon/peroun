import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import { COMMENT_MAX_CHARS, COMMENTS_MAX, REVIEW_TEXT_MAX } from "../../src/viewer/review/limits";
import * as viewerApi from "../../src/viewer/viewerApi";
import { mockVirtuoso } from "../helpers/virtuoso";
import {
  addComment,
  bar,
  bodyText,
  cards,
  commentButtonNear,
  content,
  diff,
  flush,
  hover,
  installClipboard,
  isOff,
  mount,
  numbered,
  openComment,
  repoFile,
  resetMocks,
  reviewBar,
  submit,
  textCell,
  tooltipOf,
  write,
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

beforeEach(() => {
  resetMocks();
  virtuoso.setRange(0, 9_999);
  installClipboard();
});

afterEach(cleanup);

async function plainView(lines: number) {
  const file = repoFile();
  vi.mocked(viewerApi.viewerText).mockResolvedValue(content(numbered(lines)));
  vi.mocked(viewerApi.gitFileDiffFull).mockResolvedValue(diff(file, []));
  vi.mocked(api.gitFileDiff).mockResolvedValue(diff(file, []));
  await mount(file);
  await textCell("line 1");
  return file;
}

// Tries to add a comment the view should refuse; answers the Comment button it used.
async function tryComment(text: string, note: string): Promise<HTMLElement> {
  const cell = await textCell(text);
  hover(cell);
  await waitFor(() => expect(commentButtonNear(cell)).not.toBeNull());
  const button = commentButtonNear(cell) as HTMLElement;
  if (!isOff(button)) fireEvent.click(button);
  await flush();
  const form = screen.queryByRole("form");
  if (form) {
    write(form, note);
    const add = within(form).getByRole("button", { name: /^(Add|Save)$/ });
    if (!isOff(add)) fireEvent.click(add);
    await flush();
  }
  return button;
}

test("review_limits_hold", { timeout: 180_000 }, async () => {
  expect(COMMENTS_MAX).toBe(50);
  expect(COMMENT_MAX_CHARS).toBe(4_000);
  expect(REVIEW_TEXT_MAX).toBe(64 * 1024);

  await plainView(60);
  for (let n = 1; n <= 50; n++) await addComment(`line ${n}`, `fake note ${n}`);
  expect(within(await bar()).getByText(/50 comments/)).toBeTruthy();
  const refused = await tryComment("line 51", "fake note 51");
  await waitFor(() => expect(`${bodyText()} ${tooltipOf(refused)}`).toMatch(/At most 50 comments/));
  expect(cards()).toHaveLength(50);
  expect(bodyText()).not.toContain("fake note 51");
  cleanup();

  await plainView(10);
  let form = await openComment("line 1");
  write(form, "a".repeat(4_001));
  const add = within(form).getByRole("button", { name: /^(Add|Save)$/ });
  if (!isOff(add)) fireEvent.click(add);
  await flush();
  expect(cards()).toHaveLength(0);
  form = screen.queryByRole("form") ?? (await openComment("line 1"));
  write(form, "b".repeat(4_000));
  submit(form);
  await waitFor(() => expect(cards()).toHaveLength(1));
  expect(cards()[0].textContent).toContain("b".repeat(4_000));
  cleanup();

  // Each note is 12,000 bytes of UTF-8: five fit in the review text, six do not.
  await plainView(10);
  const wide = (n: number) => `${n}${"語".repeat(3_999)}`;
  for (let n = 1; n <= 5; n++) await addComment(`line ${n}`, wide(n));
  const inBar = () => within(reviewBar() as HTMLElement);
  const send = () => inBar().getByRole("button", { name: /^Send to session/ });
  const copy = () => inBar().getByRole("button", { name: "Copy" });
  expect(isOff(send())).toBe(false);
  expect(isOff(copy())).toBe(false);
  expect(bodyText()).not.toMatch(/Too long to send at once/);
  await addComment("line 6", wide(6));
  await waitFor(() => expect(isOff(send())).toBe(true));
  expect(isOff(copy())).toBe(true);
  expect(`${bodyText()} ${tooltipOf(send())} ${tooltipOf(copy())}`).toMatch(
    /Too long to send at once/,
  );
});
