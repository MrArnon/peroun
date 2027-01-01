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

const P13 = ["p13-limit-continue", "p13-drafts"] as const;
type P13State = (typeof P13)[number];
type SceneState = Parameters<typeof sceneFor>[0];

const MARK = "Unsent draft";

// Agent programs may show only as commands in code spans.
const BRAND = /claude|anthropic|openai|codex|gemini|copilot|cursor/i;
const brands = () =>
  within(document.body)
    .queryAllByText(BRAND)
    .filter((el) => el.tagName !== "CODE");

// The text of every element an element's aria-describedby names.
const description = (el: Element) =>
  (el.getAttribute("aria-describedby") ?? "")
    .split(/\s+/)
    .filter(Boolean)
    .map((id) => document.getElementById(id)?.textContent ?? "")
    .join(" ");

const marked = () =>
  Array.from(document.querySelectorAll("[aria-describedby]")).filter((el) =>
    description(el).includes(MARK),
  );

const STATES: Record<P13State, () => void> = {
  "p13-limit-continue": () => {
    expect(document.body).toHaveTextContent(/Continues at [^·]*\d{1,2}:\d{2}/);
    expect(screen.getByRole("button", { name: "Cancel" })).toBeInTheDocument();
    expect(document.body).toHaveTextContent(/Continues at [^·]*\d{1,2}:\d{2}[^·]*·\s*Cancel/);
  },
  "p13-drafts": () => {
    const rows = marked();
    expect(rows.length).toBeGreaterThanOrEqual(2);
    for (const row of rows) expect(row).toHaveAccessibleDescription(new RegExp(MARK));
  },
};

const KEY: Record<P13State, () => Promise<unknown>> = {
  "p13-limit-continue": () => screen.findByText(/Continues at/, {}, { timeout: 5000 }),
  "p13-drafts": () => screen.findAllByRole("option", {}, { timeout: 5000 }),
};

beforeEach(() => {
  localStorage.clear();
  sessionStorage.clear();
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
  sessionStorage.clear();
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

const describedBy = (id: string): string => {
  const entry = DEMO_STATES.find((s) => s.id === id) as unknown as Record<string, unknown>;
  return Object.entries(entry ?? {})
    .filter(([key, value]) => key !== "id" && typeof value === "string")
    .map(([, value]) => value as string)
    .join(" ");
};

test("the drafts and continue scenes are listed in the demo index", () => {
  const ids = DEMO_STATES.map((s) => s.id);
  for (const state of P13) {
    expect(ids).toContain(state);
    const text = describedBy(state);
    expect(text.trim().length, `${state} has a description`).toBeGreaterThan(0);
    expect(text).not.toMatch(BRAND);
  }
});

test.each([...P13])(
  "scene %s renders",
  async (state) => {
    await show(state);
    await KEY[state]();
    await waitFor(() => STATES[state](), { timeout: 5000 });
    expect(brands()).toHaveLength(0);
  },
  30_000,
);
