import { clearMocks } from "@tauri-apps/api/mocks";
import {
  act,
  type ByRoleOptions,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { installFake } from "../../src/demo/fake";
import { AGENT_STATES, type AgentScene, DEMO_STATES, sceneFor } from "../../src/demo/scenes";
import { STEPS } from "../../src/demo/steps";
import { saveLayout } from "../../src/workspace/store";
import { stubLayout } from "../helpers/editor";
import { stubObservers } from "../media-viewer/helpers";
import { installMatchMedia, tauri } from "../theme/harness";

type Key = { role: string; options: ByRoleOptions; text?: string | RegExp };

const KEY: Record<AgentScene, Key> = {
  "agent-turn": {
    role: "figure",
    options: { name: "Diff" },
    text: "The delay now doubles with each attempt, so",
  },
  "agent-plan": {
    role: "heading",
    options: { name: "Plan" },
    text: "Cap the delay at five seconds",
  },
  "agent-permission": { role: "button", options: { name: "Allow once" } },
  "agent-sign-in": {
    role: "heading",
    options: { name: "Sign in to the agent" },
    text: "Use a key from the keychain",
  },
  "agent-options": { role: "menu", options: { name: "Options" }, text: "Run tests after edits" },
  "new-session-agent": { role: "dialog", options: { name: "New session" } },
  "agent-sessions": { role: "button", options: { name: "Resume" }, text: "Tidy the retry helper" },
  "agent-settings": {
    role: "heading",
    options: { name: "Agents" },
    text: "Protocol version",
  },
  "agent-error": {
    role: "button",
    options: { name: "Show output", expanded: true },
    text: /error: the session file is damaged/,
  },
};

const BRAND = /claude|anthropic|openai|codex|gemini|copilot|cursor/i;

const badges = () => [...document.querySelectorAll(".agent-badge")].map((b) => b.textContent);

const STATES: Partial<Record<AgentScene, () => void>> = {
  "agent-turn": () => {
    expect(document.querySelector(".status-bar")?.textContent).toContain("beta-agent");
    expect(document.body.textContent).toContain("retry.ts");
  },
  "agent-plan": () => {
    const plan = screen.getByRole("heading", { name: "Plan" }).closest("section");
    expect(plan?.querySelectorAll("li")).toHaveLength(5);
    expect(
      new Set([...(plan?.querySelectorAll("li") ?? [])].map((l) => l.dataset.status)).size,
    ).toBe(3);
  },
  "agent-permission": () => {
    expect(screen.getByRole("button", { name: "Always allow" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Deny" })).toBeInTheDocument();
  },
  "agent-sign-in": () => {
    expect(screen.getAllByRole("button", { name: /^Sign in\b/ })).toHaveLength(2);
    expect(screen.getByRole("button", { name: "Try again" })).toBeInTheDocument();
  },
  "agent-options": () => {
    expect(screen.getByRole("button", { name: "Mode: Ask first" })).toBeInTheDocument();
    const options = screen.getByRole("menu", { name: "Options" });
    expect(within(options).getByRole("group", { name: /Reasoning/ })).toBeInTheDocument();
    expect(
      within(options).getByRole("menuitemcheckbox", { name: /Run tests after edits/ }),
    ).toBeInTheDocument();
  },
  "new-session-agent": () => {
    const dialog = screen.getByRole("dialog", { name: "New session" });
    expect(within(dialog).getByRole("combobox", { name: "Agent" })).toHaveValue("beta-agent");
    expect(within(dialog).getByRole("combobox", { name: "Profile" })).toBeDisabled();
  },
  "agent-sessions": () => {
    expect(screen.getAllByRole("option", { name: /Draft the config notes/ }).length).toBe(1);
    expect(badges().filter((b) => b === "beta-agent").length).toBeGreaterThanOrEqual(4);
  },
  "agent-settings": () => {
    expect(screen.getByText("npm install -g gamma-agent")).toBeInTheDocument();
    expect(screen.getByText("Local agent")).toBeInTheDocument();
    expect(screen.getByText(/Found at \/usr\/local\/bin\/beta-agent/)).toBeInTheDocument();
  },
};

// Tool rows start folded; the scene's key is the diff an opened edit row shows.
const openToolRows = () =>
  waitFor(() => {
    const folded = screen
      .queryAllByRole("button", { expanded: false })
      .filter((b) => b.closest(".tool-card") !== null);
    for (const row of folded) fireEvent.click(row);
    expect(screen.getByRole("figure", { name: "Diff" })).toBeInTheDocument();
  });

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

test("every agent scene is listed in the demo index", () => {
  const ids = DEMO_STATES.map((s) => s.id);
  for (const state of AGENT_STATES) expect(ids).toContain(state);
});

test.each([...AGENT_STATES])(
  "scene %s shows its key element",
  async (state) => {
    const scene = sceneFor(state, Date.now());
    for (const [key, value] of Object.entries(scene.storage)) localStorage.setItem(key, value);
    saveLayout(scene.layout);
    installFake(scene);
    render(<App />);
    await act(async () => {});

    await STEPS[state]?.();
    if (state === "agent-turn") await openToolRows();

    const { role, options, text } = KEY[state];
    expect(await screen.findByRole(role, options, { timeout: 3000 })).toBeInTheDocument();
    if (text) expect((await screen.findAllByText(text)).length).toBeGreaterThan(0);
    await waitFor(() => STATES[state]?.());
    expect(within(document.body).queryAllByText(BRAND)).toHaveLength(0);
  },
  20_000,
);
