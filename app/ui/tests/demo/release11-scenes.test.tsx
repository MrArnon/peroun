import { clearMocks } from "@tauri-apps/api/mocks";
import {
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
import { PLUGIN_SERVER } from "../../src/demo/release11Data";
import {
  DEMO_STATES,
  RELEASE11_STATES,
  type Release11State,
  sceneFor,
} from "../../src/demo/scenes";
import { STEPS } from "../../src/demo/steps";
import { saveLayout } from "../../src/workspace/store";
import { stubLayout } from "../helpers/editor";
import { stubObservers } from "../media-viewer/helpers";
import { installMatchMedia, tauri } from "../theme/harness";

type Key = { role: string; options: ByRoleOptions; text?: string | RegExp };

const KEY: Record<Release11State, Key> = {
  "p10-plan-card": {
    role: "button",
    options: { name: "Send and keep planning" },
    text: "Move the export job to the worker",
  },
  "p10-plugins-marker": {
    role: "heading",
    options: { name: "Problems in open sessions" },
    text: "Added by a plugin or the agent",
  },
  "p10-terminal-moved": { role: "tab", options: { name: /Terminal — granite/, selected: true } },
  "p10-diff-wide": { role: "figure", options: { name: "Diff" }, text: "scripts/seed-rates.sql" },
  "p10-stage": { role: "button", options: { name: "Stop" }, text: "Fetching…" },
  "p10-commit": {
    role: "menu",
    options: { name: "Branches" },
    text: "The pre-commit hook stopped the commit",
  },
  "p10-terminal-drop": { role: "tab", options: { name: /Terminal — granite/, selected: true } },
  "p10-file-actions": {
    role: "textbox",
    options: { name: "New file name" },
    text: "A name has no / or \\",
  },
  "p10-sign-in": {
    role: "button",
    options: { name: "Sign in with the agent's command: sign in in a terminal" },
    text: "Sign-in: No sign-in needed",
  },
  "p10-tools-unfolded": { role: "button", options: { name: "Fold all tool details" } },
  "p10-four-panes": { role: "textbox", options: { name: /Message/ } },
  "p10-links": { role: "link", options: { name: "the weekly notes" } },
  "p10-other-folders": { role: "button", options: { name: "Other folders", expanded: false } },
  "p10-plan-limits": {
    role: "dialog",
    options: { name: "Plan limits" },
    text: "5-hour: 6% left",
  },
  "p10-account-sign-in": {
    role: "button",
    options: { name: "Open the page again" },
    text: "Your agent settings send every run to gateway.example.test",
  },
  "p10-terminal-notify": { role: "button", options: { name: /1 need you/ }, text: "Needs you" },
};

const BRAND = /claude|anthropic|openai|codex|gemini|copilot|cursor/i;

const STATES: Partial<Record<Release11State, () => void>> = {
  "p10-plan-card": () => {
    expect(screen.getByRole("textbox", { name: "Feedback" })).toHaveValue(
      "Split step 2 in two: the run, then the save.",
    );
    expect(screen.getByRole("button", { name: "Approve" })).toBeInTheDocument();
  },
  "p10-plugins-marker": () => {
    const marker = screen
      .getAllByRole("button")
      .find((b) => b.getAttribute("aria-label")?.startsWith("Plugins and MCP"));
    expect(marker?.getAttribute("aria-label")).toContain(`${PLUGIN_SERVER} failed in 2 sessions`);
    expect(document.querySelector(".mcp-problems")?.textContent).toContain(PLUGIN_SERVER);
  },
  "p10-terminal-moved": () => {
    const panes = document.querySelectorAll(".pane");
    expect(panes).toHaveLength(2);
    expect(panes[0].textContent).not.toContain("Terminal — granite");
    expect(panes[1].querySelector(".terminal-host, .xterm")).not.toBeNull();
  },
  "p10-diff-wide": () => {
    expect(document.querySelector(".changes-diff-pane")?.textContent).toContain(
      "INSERT INTO fake_rates",
    );
  },
  "p10-stage": () => {
    const notStaged = screen.getByRole("radio", { name: /Not staged/ });
    expect(notStaged).toBeChecked();
    expect(screen.getAllByRole("button", { name: /^Stage hunk 1 of / }).length).toBeGreaterThan(0);
    expect(screen.getAllByRole("button", { name: /^Discard hunk 1 of / }).length).toBeGreaterThan(
      0,
    );
  },
  "p10-commit": () => {
    expect(document.querySelector(".scm")?.textContent).toContain("↑2 ↓1");
    expect(screen.getByRole("log").textContent).toContain("fake-lint: 2 problems");
    expect(screen.getByRole("textbox", { name: "Commit message" })).toBeInTheDocument();
  },
  "p10-terminal-drop": () => {
    const rows = [...document.querySelectorAll(".xterm-rows")].map((r) => r.textContent).join("");
    expect(rows).toContain("'/work/demo/granite/assets/logo final.png'");
  },
  "p10-file-actions": () => {
    expect(screen.getByRole("textbox", { name: "New file name" })).toHaveAttribute(
      "aria-invalid",
      "true",
    );
  },
  "p10-sign-in": () => {
    const text = document.querySelector(".agent-settings")?.textContent ?? "";
    for (const line of [
      "Sign-in: Signed in as demo.person@example.invalid",
      "Sign-in: Not signed in",
      "Sign-in: No sign-in needed",
      "Sign-in: Not checked",
      "Sign-in: Unknown",
    ])
      expect(text).toContain(line);
  },
  "p10-tools-unfolded": () => {
    expect(document.querySelectorAll('.tool-toggle[aria-expanded="true"]').length).toBeGreaterThan(
      0,
    );
  },
  "p10-four-panes": () => {
    expect(document.querySelectorAll(".pane")).toHaveLength(4);
    expect(document.querySelectorAll(".composer")).toHaveLength(4);
  },
  "p10-links": () => {
    expect(screen.getByRole("link", { name: /^file:\/\// })).toBeInTheDocument();
    expect(
      screen.getByRole("link", { name: "reports/2026-01-01..2026-01-02.record.md" }),
    ).toBeInTheDocument();
  },
  "p10-other-folders": () => {
    expect(screen.getByRole("button", { name: "alpha" })).toBeInTheDocument();
    expect(screen.queryByText("Try the new parser")).toBeNull();
  },
  "p10-plan-limits": () => {
    const [low, reached] = [...document.querySelectorAll(".pane button.plan-limits-line")];
    expect(low.textContent).toContain("nearly used");
    expect(low).toHaveClass("plan-limits-low");
    expect(reached.textContent).toMatch(/^Weekly limit reached · resets /);
    expect(reached).toHaveAttribute("aria-expanded", "true");
    const rows = within(screen.getByRole("dialog", { name: "Plan limits" })).getAllByRole(
      "listitem",
    );
    expect(rows.map((r) => r.textContent?.split(" · ")[0])).toEqual([
      "5-hour 78% left",
      "Weekly limit reached",
      "Weekly, demo-large Not reported yet",
      "Extra usage, weekly 88% left",
    ]);
  },
  "p10-account-sign-in": () => {
    const rows = [...document.querySelectorAll(".profiles-panel li")];
    const work = rows.find((r) => r.textContent?.startsWith("Work account"));
    expect(work?.querySelector(".profile-default")?.textContent).toBe("Default");
    expect(screen.getAllByRole("button", { name: "Make default" })).toHaveLength(4);
    expect(screen.getByRole("button", { name: "Add a subscription account" })).toBeInTheDocument();
    const dialog = screen.getByRole("dialog", { name: "Sign in to the agent" });
    expect(dialog.textContent).toContain("Waiting for you to finish in the browser…");
    expect(within(dialog).getByText(/^https:\/\/example\.invalid\//)).toBeInTheDocument();
    expect(within(dialog).getByRole("button", { name: "Copy" })).toBeInTheDocument();
  },
  "p10-terminal-notify": () => {
    const tab = screen.getByRole("tab", { name: /Terminal — granite/ });
    expect(tab.textContent).toContain("Needs you");
    expect(tab).toHaveAttribute("aria-selected", "false");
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
  // An unmounted terminal is parked for TERMINAL_PARK_MS; let it go while the fake host is in place.
  vi.useFakeTimers();
  cleanup();
  vi.runOnlyPendingTimers();
  vi.useRealTimers();
  // Listeners let go after the unmount, which needs the fake host still in place.
  await new Promise((r) => setTimeout(r, 0));
  clearMocks();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  delete (document as { elementFromPoint?: unknown }).elementFromPoint;
});

test("every 1.1 scene is listed in the demo index", () => {
  const ids = DEMO_STATES.map((s) => s.id);
  for (const state of RELEASE11_STATES) expect(ids).toContain(state);
});

test.each([...RELEASE11_STATES])(
  "scene %s shows its key element",
  async (state) => {
    // jsdom lays out nothing, so the drop finds the terminal under any point.
    if (state === "p10-terminal-drop")
      Object.defineProperty(document, "elementFromPoint", {
        configurable: true,
        value: () => document.querySelector(".pane .xterm-screen"),
      });
    const scene = sceneFor(state, Date.now());
    for (const [key, value] of Object.entries(scene.storage)) localStorage.setItem(key, value);
    saveLayout(scene.layout);
    installFake(scene);
    render(<App />);

    await STEPS[state]?.();

    const { role, options, text } = KEY[state];
    expect((await screen.findAllByRole(role, options, { timeout: 3000 })).length).toBeGreaterThan(
      0,
    );
    if (text)
      expect((await screen.findAllByText(text, { exact: false })).length).toBeGreaterThan(0);
    await waitFor(() => STATES[state]?.());
    expect(within(document.body).queryAllByText(BRAND)).toHaveLength(0);
  },
  30_000,
);
