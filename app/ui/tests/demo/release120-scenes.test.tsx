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

const P12 = ["p12-settings-folds", "p12-activity-ticks"] as const;
type P12State = (typeof P12)[number];
type SceneState = Parameters<typeof sceneFor>[0];

const CATEGORIES = [
  "Appearance",
  "Sessions",
  "Chat",
  "Notifications",
  "Connections",
  "Viewers",
  "Language servers",
  "Agents",
];
const MENU = "Activity bar buttons";

// Agent programs may show only as commands in code spans.
const BRAND = /claude|anthropic|openai|codex|gemini|copilot|cursor/i;
const brands = () =>
  within(document.body)
    .queryAllByText(BRAND)
    .filter((el) => el.tagName !== "CODE");

const labelOf = (el: HTMLElement) => {
  const copy = el.cloneNode(true) as HTMLElement;
  for (const mark of copy.querySelectorAll(".explorer-menu-mark")) mark.remove();
  return copy.textContent;
};

const foldToggle = (name: string) =>
  within(screen.getByRole("heading", { name, level: 3 })).getByRole("button");

const STATES: Record<P12State, () => void> = {
  "p12-settings-folds": () => {
    const sidebar = screen.getByRole("complementary", { name: "Settings" });
    for (const name of CATEGORIES) {
      const toggle = foldToggle(name);
      expect(sidebar.contains(toggle)).toBe(true);
      const shut = name === "Chat" || name === "Notifications";
      expect(toggle, name).toHaveAttribute("aria-expanded", shut ? "false" : "true");
      const body = document.getElementById(toggle.getAttribute("aria-controls") ?? "");
      expect(body?.hidden, `${name}'s body hidden`).toBe(shut);
    }
    expect(within(sidebar).getByRole("button", { name: "Fold all" })).toBeInTheDocument();
  },
  "p12-activity-ticks": () => {
    const menu = screen.getByRole("menu", { name: MENU });
    const items = within(menu).getAllByRole("menuitemcheckbox");
    expect(items.map(labelOf)).toEqual([
      "Sessions",
      "Files",
      "Search",
      "Plugins and MCP",
      "Agent configuration",
      "Settings",
    ]);
    const checked = ["true", "true", "false", "true", "false", "true"];
    expect(items.map((i) => i.getAttribute("aria-checked"))).toEqual(checked);
    expect(items.map((i) => i.querySelector(".explorer-menu-mark")?.textContent)).toEqual(
      checked.map((c) => (c === "true" ? "✓" : "")),
    );
    expect(items[5]).toHaveAttribute("aria-disabled", "true");
    const bar = screen.getByRole("navigation", { name: "Activity" });
    expect(within(bar).queryByRole("button", { name: "Search" })).toBeNull();
    expect(within(bar).queryByRole("button", { name: "Agent configuration" })).toBeNull();
  },
};

const KEY: Record<P12State, () => Promise<unknown>> = {
  "p12-settings-folds": () =>
    screen.findByRole("heading", { name: "Notifications", level: 3 }, { timeout: 3000 }),
  "p12-activity-ticks": () => screen.findByRole("menu", { name: MENU }, { timeout: 3000 }),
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

async function show(state: P12State) {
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

test("every 1.2.0 scene is listed in the demo index with its description", () => {
  const ids = DEMO_STATES.map((s) => s.id);
  for (const state of P12) {
    expect(ids).toContain(state);
    const text = describedBy(state);
    expect(text.trim().length, `${state} has a description`).toBeGreaterThan(0);
    expect(text).not.toMatch(BRAND);
  }
});

test.each([...P12])(
  "scene %s shows its key element",
  async (state) => {
    await show(state);
    await KEY[state]();
    await waitFor(() => STATES[state](), { timeout: 3000 });
    expect(brands()).toHaveLength(0);
  },
  30_000,
);
