import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const KEY = "peroun.drafts";
const OLD = "a:claude-code|/fake/dir|fake-old";
const X = "a:claude-code|/fake/dir|fake-x";
const Y = "a:claude-code|/fake/dir|fake-y";

type Drafts = typeof import("../../src/chat/drafts");

async function window(): Promise<Drafts> {
  vi.resetModules();
  await import("../../src/api");
  resetApi();
  return import("../../src/chat/drafts");
}

function Box({ mod, name, draftKey }: { mod: Drafts; name: string; draftKey: string }) {
  const [v, setV] = useState("");
  mod.useDraft(name, draftKey, v, setV, false, false);
  return <textarea aria-label={name} value={v} onChange={(e) => setV(e.target.value)} />;
}

const stored = () => JSON.parse(localStorage.getItem(KEY) ?? "{}") as Record<string, unknown>;

const type = async (name: string, text: string) => {
  fireEvent.change(screen.getByRole("textbox", { name }), { target: { value: text } });
  await act(() => new Promise((r) => setTimeout(r, 650)));
};

beforeEach(() => {
  localStorage.clear();
  localStorage.setItem(
    KEY,
    JSON.stringify({ [OLD]: { text: "fake old", at: Date.now(), attachments: false } }),
  );
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

test("a_window_keeps_the_drafts_another_saved", async () => {
  const b = await window();
  expect(b.hasDraft(OLD)).toBe(true);
  const a = await window();
  render(<Box mod={a} name="A" draftKey={X} />);
  await type("A", "fake words of window A");
  expect(Object.keys(stored())).toEqual(expect.arrayContaining([OLD, X]));

  render(<Box mod={b} name="B" draftKey={Y} />);
  await type("B", "fake words of window B");
  expect(Object.keys(stored()).sort()).toEqual([OLD, X, Y].sort());
});

test("a_forget_in_one_window_holds_after_another_edits", async () => {
  const b = await window();
  expect(b.hasDraft(OLD)).toBe(true);
  const a = await window();
  a.writeDrafts("a", {});
  render(<Box mod={b} name="B" draftKey={Y} />);
  await type("B", "fake words of window B");
  expect(Object.keys(stored())).toEqual([Y]);
});

test("a_fill_before_the_box_mounts_is_applied_when_it_shows", async () => {
  localStorage.clear();
  const a = await window();
  a.fillUnlessDraft(X, "Continue where you stopped.");
  render(<Box mod={a} name="A" draftKey={X} />);
  expect(screen.getByRole("textbox", { name: "A" })).toHaveValue("Continue where you stopped.");
  await act(() => new Promise((r) => setTimeout(r, 650)));
  expect(stored()[X], "a fill is not an edit").toBeUndefined();
});

test("a_kept_draft_wins_over_a_pending_fill", async () => {
  const a = await window();
  a.fillUnlessDraft(OLD, "Continue where you stopped.");
  render(<Box mod={a} name="A" draftKey={OLD} />);
  expect(screen.getByRole("textbox", { name: "A" })).toHaveValue("fake old");
});

test("a_store_refusing_writes_keeps_every_draft_and_clears_a_sent_one", async () => {
  localStorage.clear();
  const a = await window();
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new Error("fake quota");
  });
  render(<Box mod={a} name="X" draftKey={X} />);
  await type("X", "fake words of X");
  render(<Box mod={a} name="Y" draftKey={Y} />);
  await type("Y", "fake words of Y");
  expect(a.hasDraft(X), "the first draft stays").toBe(true);
  expect(a.hasDraft(Y)).toBe(true);
  act(() => a.clearDraft(X));
  expect(a.hasDraft(X), "a sent draft goes").toBe(false);
  expect(a.hasDraft(Y)).toBe(true);
  vi.restoreAllMocks();
});
