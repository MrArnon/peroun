import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { installFake } from "../../src/demo/fake";
import { DEMO_STATES, sceneFor } from "../../src/demo/scenes";
import { STEPS } from "../../src/demo/steps";
import { saveLayout } from "../../src/workspace/store";
import { stubLayout } from "../helpers/editor";
import { stubObservers } from "../media-viewer/helpers";
import { installMatchMedia, tauri } from "../theme/harness";

const P13 = ["p13-quit-dialog", "p13-interrupted"] as const;
type P13State = (typeof P13)[number];
type SceneState = Parameters<typeof sceneFor>[0];

// Agent programs may show only as commands in code spans.
const BRAND = /claude|anthropic|openai|codex|gemini|copilot|cursor/i;
const brands = () =>
  within(document.body)
    .queryAllByText(BRAND)
    .filter((el) => el.tagName !== "CODE");

const LINE = /^Interrupted( when Peroun quit|: Peroun stopped unexpectedly)$/;

const describedText = (el: Element) =>
  (el.getAttribute("aria-describedby") ?? "")
    .split(/\s+/)
    .filter(Boolean)
    .map((id) => document.getElementById(id)?.textContent ?? "")
    .join(" ");

const STATES: Record<P13State, () => void> = {
  "p13-quit-dialog": () => {
    const dialog = screen.getByRole("alertdialog", {
      name: "3 sessions are not finished. Quit anyway?",
    });
    const items = within(dialog).getAllByRole("listitem");
    const text = items.map((li) => li.textContent ?? "");
    expect(text.filter((t) => /working/.test(t))).toHaveLength(2);
    expect(text.filter((t) => /needs you/.test(t))).toHaveLength(1);
    expect(within(dialog).getByRole("button", { name: "Keep working" })).toHaveFocus();
    expect(within(dialog).getByRole("button", { name: "Quit" })).toBeInTheDocument();
  },
  "p13-interrupted": () => {
    const line = screen.getByText(LINE);
    expect(line.closest('[role="status"]')).not.toBeNull();
    for (const name of ["Resume", "Resume and continue", "Dismiss"]) {
      expect(screen.getAllByRole("button", { name }).length).toBeGreaterThan(0);
    }
    const marked = [...document.querySelectorAll("[aria-describedby]")].filter((el) =>
      /\bInterrupted\b/.test(describedText(el)),
    );
    expect(marked.length, "a history row is marked").toBeGreaterThan(0);
  },
};

const KEY: Record<P13State, () => Promise<unknown>> = {
  "p13-quit-dialog": () => screen.findByRole("alertdialog", {}, { timeout: 3000 }),
  "p13-interrupted": () => screen.findByText(LINE, {}, { timeout: 3000 }),
};

beforeEach(() => {
  localStorage.clear();
  // The activity bar's list follows its storage event.
  dispatchEvent(new StorageEvent("storage", { key: null }));
  installMatchMedia(false);
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  stubLayout();
  stubObservers();
  Element.prototype.scrollIntoView = vi.fn();
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(null);
  (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = false;
});

afterEach(async () => {
  vi.useFakeTimers();
  cleanup();
  vi.runOnlyPendingTimers();
  vi.useRealTimers();
  await new Promise((r) => setTimeout(r, 0));
  clearMocks();
  vi.restoreAllMocks();
  localStorage.clear();
  dispatchEvent(new StorageEvent("storage", { key: null }));
  window.history.replaceState(null, "", "/");
});

async function show(state: P13State) {
  const scene = sceneFor(state as SceneState, Date.now());
  for (const [key, value] of Object.entries(scene.storage)) localStorage.setItem(key, value);
  saveLayout(scene.layout);
  installFake(scene);
  render(<App />);
  await (STEPS as Record<string, (() => Promise<void> | void) | undefined>)[state]?.();
}

// The words an entry of the demo index shows beside its id.
const describedBy = (id: string): string => {
  const entry = DEMO_STATES.find((s) => s.id === id) as unknown as Record<string, unknown>;
  return Object.entries(entry ?? {})
    .filter(([key, value]) => key !== "id" && typeof value === "string")
    .map(([, value]) => value as string)
    .join(" ");
};

test("both 1.3.0 quit scenes are listed in the demo index with their description", () => {
  const ids = DEMO_STATES.map((s) => s.id);
  for (const state of P13) {
    expect(ids).toContain(state);
    const text = describedBy(state);
    expect(text.trim().length, `${state} has a description`).toBeGreaterThan(0);
    expect(text).not.toMatch(BRAND);
  }
});

test.each([...P13])(
  "scene %s shows its key element",
  async (state) => {
    await show(state);
    await KEY[state]();
    await waitFor(() => STATES[state](), { timeout: 3000 });
    expect(brands()).toHaveLength(0);
  },
  30_000,
);
