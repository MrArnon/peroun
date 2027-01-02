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

const P13 = ["p13-settings-folded", "p13-node-missing", "p13-node-old", "p13-keep-awake"] as const;
type P13State = (typeof P13)[number];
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

// Agent programs may show only as commands in code spans.
const BRAND = /claude|anthropic|openai|codex|gemini|copilot|cursor/i;
const brands = () =>
  within(document.body)
    .queryAllByText(BRAND)
    .filter((el) => el.tagName !== "CODE");

const has = (text: string) => (_: string, el: Element | null) =>
  el !== null &&
  (el.textContent ?? "").includes(text) &&
  [...el.children].every((child) => !(child.textContent ?? "").includes(text));

const foldToggle = (name: string) =>
  within(screen.getByRole("heading", { name, level: 3 })).getByRole("button");

const AWAKE = "Keeping the computer awake: 2 sessions working";

const STATES: Record<P13State, () => void> = {
  "p13-settings-folded": () => {
    const sidebar = screen.getByRole("complementary", { name: "Settings" });
    for (const name of CATEGORIES) {
      const toggle = foldToggle(name);
      expect(sidebar.contains(toggle)).toBe(true);
      expect(toggle, name).toHaveAttribute("aria-expanded", "false");
    }
    expect(within(sidebar).getByRole("button", { name: "Unfold all" })).toBeInTheDocument();
  },
  "p13-node-missing": () => {
    expect(screen.getByText(has("Node.js is needed"))).toBeInTheDocument();
    expect(screen.getByText(has("brew install node"))).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Copy the install command" })).toBeInTheDocument();
    expect(screen.getByText(has("https://nodejs.org/en/download"))).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Check again" })).toBeInTheDocument();
  },
  "p13-node-old": () => {
    const sidebar = screen.getByRole("complementary", { name: "Settings" });
    expect(foldToggle("Agents")).toHaveAttribute("aria-expanded", "true");
    expect(within(sidebar).getByText(has("Node.js 22 or later is needed"))).toBeInTheDocument();
    expect(within(sidebar).getByText(has("Found: 20.11.1 at "))).toBeInTheDocument();
  },
  "p13-keep-awake": () => {
    const button = screen.getByRole("button", { name: AWAKE });
    expect(button).toHaveClass("status-awake");
  },
};

const KEY: Record<P13State, () => Promise<unknown>> = {
  "p13-settings-folded": () =>
    screen.findByRole("heading", { name: "Agents", level: 3 }, { timeout: 3000 }),
  "p13-node-missing": () => screen.findByRole("button", { name: "Check again" }, { timeout: 3000 }),
  "p13-node-old": () => screen.findByRole("button", { name: "Check again" }, { timeout: 3000 }),
  "p13-keep-awake": () => screen.findByRole("button", { name: AWAKE }, { timeout: 3000 }),
};

beforeEach(() => {
  localStorage.clear();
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

// As demo/main.tsx does: storage cleared, the fold key seeded only when the scene sets it.
async function show(state: P13State) {
  const scene = sceneFor(state as SceneState, Date.now());
  localStorage.clear();
  localStorage.removeItem("peroun.settingsFolded");
  for (const [key, value] of Object.entries(scene.storage)) localStorage.setItem(key, value);
  if (!("peroun.settingsFolded" in scene.storage) && state !== "p13-settings-folded")
    localStorage.setItem("peroun.settingsFolded", "[]");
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

test("every 1.3.0 scene is listed in the demo index with its description", () => {
  const ids = DEMO_STATES.map((s) => s.id);
  for (const state of P13) {
    expect(ids).toContain(state);
    const text = describedBy(state);
    expect(text.trim().length, `${state} has a description`).toBeGreaterThan(0);
    expect(text).not.toMatch(BRAND);
  }
});

test("the folded scene's storage leaves the fold key out", () => {
  const scene = sceneFor("p13-settings-folded" as SceneState, Date.now());
  expect(Object.keys(scene.storage)).not.toContain("peroun.settingsFolded");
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
