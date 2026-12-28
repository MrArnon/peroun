import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { mockVirtuoso } from "../helpers/virtuoso";
import {
  addComment,
  answerWith,
  bar,
  cards,
  installClipboard,
  MAIN,
  mount,
  repoFile,
  resetMocks,
  reviewBar,
} from "./support";

type Ask = (() => Promise<boolean>) | null;
const guards = vi.hoisted(() => ({ asks: [] as unknown[] }));

// Draws the real slot and records each check it hands to the tab's close.
vi.mock("../../src/viewer/review/ReviewSlot", async (importOriginal) => {
  const actual = await importOriginal<Record<string, unknown>>();
  const { createElement } = await import("react");
  const stable = new WeakMap<object, (ask: unknown) => void>();
  const none = (ask: unknown) => {
    guards.asks.push(ask);
  };
  const recorder = (guard: unknown) => {
    if (typeof guard !== "function") return none;
    let found = stable.get(guard);
    if (!found) {
      found = (ask: unknown) => {
        guards.asks.push(ask);
        (guard as (a: unknown) => void)(ask);
      };
      stable.set(guard, found);
    }
    return found;
  };
  const out: Record<string, unknown> = { ...actual };
  for (const [name, value] of Object.entries(actual)) {
    const component = name === "default" || /^[A-Z]/.test(name);
    const drawable =
      typeof value === "function" ||
      (typeof value === "object" && value !== null && "$$typeof" in value);
    if (!component || !drawable) continue;
    const Real = value as ComponentType<Record<string, unknown>>;
    out[name] = (props: Record<string, unknown>) =>
      createElement(Real, { ...props, guard: recorder(props.guard) });
  }
  return out;
});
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

mockVirtuoso();

beforeEach(() => {
  resetMocks();
  installClipboard();
  guards.asks.length = 0;
});

afterEach(cleanup);

function lastAsk(): () => Promise<boolean> {
  const ask = guards.asks.at(-1) as Ask | undefined;
  if (typeof ask !== "function") throw new Error("no close check is set");
  return ask;
}

async function asked(question: string) {
  let answer: Promise<boolean> = Promise.resolve(false);
  act(() => {
    answer = lastAsk()();
  });
  const text = await screen.findByText(question);
  const dialog = text.closest<HTMLElement>('[role="dialog"], [role="alertdialog"]');
  if (!dialog) throw new Error(`"${question}" is not in a dialog`);
  return { answer, dialog };
}

test("closing_with_comments_asks", async () => {
  const file = repoFile();
  answerWith(file, MAIN);
  await mount(file);
  await addComment("bravo", "fake first note");
  await addComment("alpha", "fake second note");
  await waitFor(() => expect(typeof guards.asks.at(-1)).toBe("function"));

  const first = await asked("Discard 2 comments?");
  const buttons = within(first.dialog).getAllByRole("button");
  expect(buttons[0]).toHaveTextContent(/^Cancel$/);
  expect(buttons.some((b) => /^Discard$/.test(b.textContent?.trim() ?? ""))).toBe(true);
  await waitFor(() => expect(document.activeElement).toBe(buttons[0]));
  fireEvent.click(buttons[0]);
  await expect(first.answer).resolves.toBe(false);
  await waitFor(() => expect(screen.queryByText("Discard 2 comments?")).toBeNull());
  expect(cards()).toHaveLength(2);

  const second = await asked("Discard 2 comments?");
  fireEvent.click(within(second.dialog).getByRole("button", { name: "Discard" }));
  await expect(second.answer).resolves.toBe(true);

  if (reviewBar()) fireEvent.click(within(await bar()).getByRole("button", { name: "Clear" }));
  await waitFor(() => expect(guards.asks.at(-1)).toBeNull());
});
