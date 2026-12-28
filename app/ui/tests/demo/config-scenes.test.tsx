import { clearMocks } from "@tauri-apps/api/mocks";
import {
  act,
  type ByRoleOptions,
  cleanup,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { installFake } from "../../src/demo/fake";
import { CONFIG_STATES, type ConfigState, DEMO_STATES, sceneFor } from "../../src/demo/scenes";
import { STEPS } from "../../src/demo/steps";
import { saveLayout } from "../../src/workspace/store";
import { stubLayout } from "../helpers/editor";
import { stubObservers } from "../media-viewer/helpers";
import { installMatchMedia, tauri } from "../theme/harness";

type Key = { role: string; options: ByRoleOptions; text?: string | RegExp };

const KEY: Record<ConfigState, Key> = {
  "config-settings": { role: "list", options: { name: "Levels" }, text: "demo-large" },
  "config-hooks": {
    role: "switch",
    options: { name: "Hook runs: Project PostToolUse Edit|Write", checked: false },
    text: "Hooks run: User level turns them off, overridden by Project level",
  },
  "config-files": {
    role: "heading",
    options: { name: /^Agents/ },
    text: /The front matter does not parse/,
  },
  "config-form": { role: "radiogroup", options: { name: "Default mode" } },
  "config-review": {
    role: "dialog",
    options: { name: "Review changes to settings.json" },
    text: "Reaches 2 open sessions; 1 needs a restart",
  },
  "config-run": {
    role: "region",
    options: { name: "Test run" },
    text: "Blocks; the agent sees the error output",
  },
  "config-editor": {
    role: "dialog",
    options: { name: "Review changes to INSTRUCTIONS.md" },
    text: /name the licence/,
  },
  "config-notice": {
    role: "menuitem",
    options: { name: "Restart session" },
    text: /Restart the session to use it/,
  },
};

const BRAND = /claude|anthropic|openai|codex|gemini|copilot|cursor/i;

const texts = (selector: string) =>
  [...document.querySelectorAll(selector)].map((e) => e.textContent?.trim());

const STATES: Partial<Record<ConfigState, () => void>> = {
  "config-settings": () => {
    expect(
      within(screen.getByRole("list", { name: "Levels" })).getAllByRole("listitem").length,
    ).toBeGreaterThanOrEqual(5);
    expect(texts(".cfg-overridden")).toContain("User sets demo-medium; overridden");
    expect(texts(".cfg-hidden")).toContain("Hidden");
    const words = texts(".cfg-entries .cfg-level-word");
    expect(words).toContain("User");
    expect(words).toContain("Project");
  },
  "config-hooks": () => {
    expect(
      screen.getByRole("switch", { name: "Hook runs: Managed PreToolUse Bash" }),
    ).toBeDisabled();
    expect(
      screen.getByRole("switch", { name: "Hook runs: User SessionStart startup" }),
    ).toBeChecked();
    expect(
      screen.getByRole("switch", { name: "Hook runs: Project PreToolUse Bash" }),
    ).toBeChecked();
  },
  "config-files": () => {
    const counts = texts(".cfg-group h3 .cfg-count").map(Number);
    expect(counts).toHaveLength(7);
    // The demo has no keyboard settings file until its own scenes are added.
    for (const n of counts.slice(0, 6)) expect(n).toBeGreaterThan(0);
    expect(screen.getByText("Overridden by Project", { exact: false })).toBeInTheDocument();
  },
  "config-form": () => {
    expect(screen.getByRole("combobox", { name: "Level" })).toHaveValue("project");
    expect(screen.getByRole("textbox", { name: "Rule" })).toHaveValue("Bash(npm run build)");
    expect(screen.getByRole("button", { name: "Review" })).toBeEnabled();
  },
  "config-review": () => {
    const changes = screen.getByRole("list", { name: "Code changes" });
    expect(changes.textContent).toContain("npm run lint --silent");
    expect(screen.getByRole("button", { name: "Save" })).toBeEnabled();
  },
  "config-run": () => {
    expect(screen.getByRole("heading", { name: "Standard output" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Standard error" })).toBeInTheDocument();
    expect(screen.getByText("1,536 bytes not shown")).toBeInTheDocument();
    expect(screen.getByText("Exit code 2, 0.4 s")).toBeInTheDocument();
  },
  "config-editor": () => {
    expect(screen.getByRole("button", { name: "Save" })).toBeEnabled();
    expect(screen.getByText("Reaches 1 open session")).toBeInTheDocument();
  },
  "config-notice": () => {
    const item = screen.getByRole("menuitem", { name: "Restart session" });
    expect(item).not.toHaveAttribute("aria-disabled", "true");
  },
};

beforeEach(() => {
  localStorage.clear();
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
  cleanup();
  // Listeners let go after the unmount, which needs the fake host still in place.
  await new Promise((r) => setTimeout(r, 0));
  clearMocks();
  vi.unstubAllGlobals();
});

test("every configuration scene is listed in the demo index", () => {
  const ids = DEMO_STATES.map((s) => s.id);
  for (const state of CONFIG_STATES) expect(ids).toContain(state);
});

test.each([...CONFIG_STATES])(
  "scene %s shows its key element",
  async (state) => {
    const scene = sceneFor(state, Date.now());
    for (const [key, value] of Object.entries(scene.storage)) localStorage.setItem(key, value);
    saveLayout(scene.layout);
    installFake(scene);
    render(<App />);
    await act(async () => {});

    await STEPS[state]?.();

    const { role, options, text } = KEY[state];
    expect(await screen.findByRole(role, options, { timeout: 3000 })).toBeInTheDocument();
    if (text) expect((await screen.findAllByText(text)).length).toBeGreaterThan(0);
    await waitFor(() => STATES[state]?.());
    expect(within(document.body).queryAllByText(BRAND)).toHaveLength(0);
  },
  20_000,
);
