import { clearMocks } from "@tauri-apps/api/mocks";
import { type ByRoleOptions, cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test } from "vitest";
import App from "../../src/App";
import { installFake } from "../../src/demo/fake";
import { MANAGER_STATES, type ManagerState, sceneFor } from "../../src/demo/scenes";
import { STEPS } from "../../src/demo/steps";
import { saveLayout } from "../../src/workspace/store";
import { installMatchMedia, tauri } from "../theme/harness";

type Key = { role: string; options: ByRoleOptions; text?: string };

const KEY: Record<ManagerState, Key> = {
  plugins: { role: "switch", options: { name: "slow-indexer", busy: true } },
  "plugin-details": {
    role: "region",
    options: { name: "code-review" },
    text: "about 1,840 tokens every turn",
  },
  "install-menu": { role: "menu", options: { name: "Install release-notes" } },
  "reload-banner": { role: "button", options: { name: "Reload open sessions" } },
  marketplaces: { role: "button", options: { name: "Update shared-list" } },
  "mcp-servers": { role: "button", options: { name: "Sign in" }, text: "Health command failed" },
  "mcp-details-keychain": {
    role: "region",
    options: { name: "docs-search" },
    text: "•••• in the keychain",
  },
  "mcp-details-config": {
    role: "region",
    options: { name: "files" },
    text: "•••• in the agent's config file",
  },
  "mcp-add-program": { role: "textbox", options: { name: "Variable name 1" } },
  "mcp-add-web": { role: "textbox", options: { name: "Header name 1" } },
  "problem-marker": { role: "button", options: { name: "Plugins and MCP, 2 problems" } },
};

const BRAND = /claude|anthropic|openai|codex|gemini|copilot|cursor/i;

const texts = (root: HTMLElement, all: string[]) => {
  for (const t of all) expect(within(root).getAllByText(t).length, t).toBeGreaterThan(0);
};

// The scenes that stand for "every state" are checked state by state.
const STATES: Partial<Record<ManagerState, () => void>> = {
  plugins: () => {
    const list = screen.getByRole("list", { name: "Installed plugins" });
    const on = (name: string) => within(list).getByRole("switch", { name });
    expect(on("code-review")).toHaveAttribute("aria-checked", "true");
    expect(on("test-runner")).toHaveAttribute("aria-checked", "false");
    expect(on("org-standards")).toBeDisabled();
    texts(list, ["On", "Off", "Problem", "Managed", "Update to 2.1.0", "set by your organisation"]);
    texts(list, ["The plugin's manifest could not be read: the name is missing."]);
  },
  "mcp-servers": () => {
    const list = screen.getByRole("list", { name: "MCP servers" });
    texts(list, [
      "Connected",
      "Failed",
      "Needs sign-in",
      "Needs approval",
      "Starting",
      "Off",
      "Not checked",
      "Unknown",
      "Health command failed",
      "from plugin code-review",
      "set by your organisation",
    ]);
    expect(list.textContent).toContain("in 1 open session");
  },
};

beforeEach(() => {
  localStorage.clear();
  installMatchMedia(false);
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  // The scene steps drive the rendered app the way a browser does, outside act.
  (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = false;
});

afterEach(() => {
  cleanup();
  clearMocks();
});

test.each(MANAGER_STATES)(
  "manager scene %s shows its key element",
  async (state) => {
    const scene = sceneFor(state, Date.now());
    for (const [key, value] of Object.entries(scene.storage)) localStorage.setItem(key, value);
    saveLayout(scene.layout);
    installFake(scene);
    render(<App />);

    await STEPS[state]?.();

    const { role, options, text } = KEY[state];
    expect(await screen.findByRole(role, options, { timeout: 3000 })).toBeInTheDocument();
    if (text) expect((await screen.findAllByText(text)).length).toBeGreaterThan(0);
    STATES[state]?.();
    expect(document.body.textContent ?? "").not.toMatch(BRAND);
  },
  15_000,
);
