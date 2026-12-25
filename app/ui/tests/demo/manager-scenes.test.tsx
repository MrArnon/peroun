import { clearMocks } from "@tauri-apps/api/mocks";
import { type ByRoleOptions, cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test } from "vitest";
import App from "../../src/App";
import { LONG_FILE, REFUSED } from "../../src/demo/composer";
import { installFake } from "../../src/demo/fake";
import {
  CHECK_STATES,
  type CheckState,
  COMPOSER_STATES,
  type ComposerState,
  MANAGER_STATES,
  type ManagerState,
  sceneFor,
} from "../../src/demo/scenes";
import { STEPS } from "../../src/demo/steps";
import { saveLayout } from "../../src/workspace/store";
import { installMatchMedia, tauri } from "../theme/harness";

type Key = { role: string; options: ByRoleOptions; text?: string };

type State = ManagerState | CheckState | ComposerState;

const KEY: Record<State, Key> = {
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
  "available-long": {
    role: "list",
    options: { name: "Available plugins" },
    text: "Available · 5,000",
  },
  "available-filter": {
    role: "option",
    options: { name: "local-plugins (1,667)", selected: true },
  },
  "available-details": {
    role: "region",
    options: { name: "harbor-beacon-15" },
    text: "about 2,415 tokens when used",
  },
  "actions-menu-last-row": {
    role: "menu",
    options: { name: "More actions for installed-harbor-40" },
  },
  "mcp-actions-menu": { role: "menu", options: { name: "More actions for docs-search" } },
  "long-text": { role: "button", options: { name: /^Read /, expanded: true } },
  notifications: {
    role: "button",
    options: { name: "Send a test notification" },
    text: "Sent. If nothing appeared, allow notifications for Peroun in your system's notification settings and check that do-not-disturb is off.",
  },
  modes: { role: "button", options: { name: "Mode: Accept edits" }, text: "Failed" },
  attachments: { role: "list", options: { name: "Attachments" }, text: REFUSED },
  "image-preview": { role: "dialog", options: { name: "Image preview" } },
  "mention-picker": {
    role: "listbox",
    options: { name: "Files and folders" },
    text: "More match; keep typing.",
  },
  "mode-cycle": { role: "button", options: { name: "Mode: Plan" }, text: "Mode: Plan" },
  queue: { role: "textbox", options: { name: "Queued message" }, text: "Queue paused" },
  "message-actions": { role: "menu", options: { name: "Message actions" } },
  "message-actions-running": {
    role: "menuitem",
    options: { name: "Rewind files to here", description: "Stop the agent first" },
  },
  rewind: {
    role: "log",
    options: { name: "Messages" },
    text: "Files rewound: 4 files 1 file was left as it is.",
  },
  tasks: { role: "list", options: { name: "Tasks" }, text: "Clear finished" },
  changes: { role: "region", options: { name: "Changes" }, text: "<U+202E>" },
  "session-marks": { role: "menu", options: { name: "Session" } },
  "session-filter": {
    role: "menuitemradio",
    options: { name: /Archived/, checked: true },
  },
  "rename-dialog": { role: "dialog", options: { name: "Rename session" } },
  "terminal-tab": { role: "tab", options: { name: "Terminal — granite", selected: true } },
  "fork-tab": { role: "tab", options: { name: "prism", selected: true } },
};

const BRAND = /claude|anthropic|openai|codex|gemini|copilot|cursor/i;

// Style sheets the terminal adds name its own classes, which are no text on the page.
const shownText = () => {
  const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  let out = "";
  for (let n = walk.nextNode(); n; n = walk.nextNode())
    if (!n.parentElement?.closest("style, script")) out += n.textContent;
  return out;
};

const texts = (root: HTMLElement, all: string[]) => {
  for (const t of all) expect(within(root).getAllByText(t).length, t).toBeGreaterThan(0);
};

// The scenes that stand for "every state" are checked state by state.
const STATES: Partial<Record<State, () => void>> = {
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
  "available-filter": () => {
    expect(screen.getByRole("searchbox", { name: "Search plugins" })).toHaveValue("harbor");
  },
  "long-text": () => {
    expect(screen.getAllByText(/a-file-name-without-any-spaces-at-all/).length).toBeGreaterThan(2);
    expect(screen.getByRole("table")).toBeInTheDocument();
  },
  notifications: () => {
    expect(document.body.textContent).toContain(
      "was not shown: no notification service is running.",
    );
  },
  modes: () => {
    const pills = ["Plan", "Auto", "Accept edits", "Manual"].map((m) =>
      screen.getByRole("button", { name: `Mode: ${m}` }),
    );
    expect(pills.map((p) => p.closest(".composer")?.getAttribute("data-mode"))).toEqual([
      "plan",
      "auto",
      "acceptEdits",
      "default",
    ]);
    expect(screen.getAllByText("Needs you").length).toBeGreaterThan(0);
    expect(screen.getAllByRole("tab", { name: /epsilon/ }).length).toBeGreaterThan(0);
    expect(document.activeElement).toBe(pills[0].closest(".composer")?.querySelector("textarea"));
  },
  attachments: () => {
    const list = screen.getByRole("list", { name: "Attachments" });
    expect(within(list).getAllByRole("listitem")).toHaveLength(4);
    expect(within(list).getByRole("button", { name: "Preview flow-diagram.webp" })).toBeVisible();
    texts(list, ["components", LONG_FILE]);
  },
  "image-preview": () => {
    expect(screen.getByRole("dialog", { name: "Image preview" })).toHaveTextContent(
      "1600 × 900 pixels",
    );
  },
  "mention-picker": () => {
    const list = screen.getByRole("listbox", { name: "Files and folders" });
    expect(within(list).getByRole("option", { name: "src/components/" })).toBeVisible();
    expect(within(list).getAllByRole("option").length).toBeGreaterThan(5);
  },
  queue: () => {
    expect(screen.getAllByRole("list", { name: "Queued messages" })).toHaveLength(2);
    expect(screen.getByRole("button", { name: "Send next" })).toBeEnabled();
    expect(screen.getAllByRole("button", { name: "Edit queued message" })).toHaveLength(4);
  },
  "message-actions": () => {
    const items = within(screen.getByRole("menu")).getAllByRole("menuitem");
    expect(items.map((i) => i.textContent)).toEqual([
      "Rewind files to here",
      "Fork from here",
      "Fork and rewind files",
    ]);
    for (const i of items) expect(i).not.toHaveAttribute("aria-disabled");
    const sent = screen.getByRole("list", { name: "Attachments" });
    expect(sent.querySelectorAll("img")).toHaveLength(2);
  },
  tasks: () => {
    const list = screen.getByRole("list", { name: "Tasks" });
    texts(list, ["Running", "Finished", "Failed", "Show more"]);
    texts(list, ["Subagent: code-reviewer · 1 min 34 s · 18.4k tokens · 12 tool uses"]);
    expect(within(list).getAllByRole("button", { name: "Stop" })).toHaveLength(2);
  },
  changes: () => {
    const view = screen.getByRole("region", { name: "Changes" });
    texts(view, ["<U+200B>", "Not shown: ignored by git", ".env.local", "/work/shared/notes.md"]);
    texts(view, ["Binary", "Compared with the last commit"]);
    expect(within(view).getByRole("button", { current: true })).toHaveTextContent("export.ts");
  },
  "session-marks": () => {
    expect(screen.getByRole("group", { name: "Pinned" })).toBeInTheDocument();
    expect(screen.getByRole("option", { name: "Sync job: retry with backoff" })).toBeVisible();
    expect(screen.getByRole("menuitem", { name: "Unpin" })).toBeVisible();
    expect(screen.getAllByText("Unread").length).toBeGreaterThan(1);
  },
  "session-filter": () => {
    expect(screen.getByRole("option", { name: "Tidy the build script" })).toBeVisible();
    expect(screen.queryByRole("option", { name: "Draft release notes" })).toBeNull();
  },
  "rename-dialog": () => {
    expect(screen.getByRole("textbox", { name: "Session name" })).toHaveValue(
      "Sync job: retry with backoff",
    );
  },
  "fork-tab": () => {
    expect(screen.getAllByRole("tab", { name: "prism" })).toHaveLength(2);
    const boxes = screen.getAllByRole<HTMLTextAreaElement>("textbox", { name: "Message" });
    expect(boxes.map((b) => b.value)).toContain("Why did you move the guide?");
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

test.each([...MANAGER_STATES, ...CHECK_STATES, ...COMPOSER_STATES])(
  "scene %s shows its key element",
  async (state) => {
    const scene = sceneFor(state, Date.now());
    for (const [key, value] of Object.entries(scene.storage)) localStorage.setItem(key, value);
    // Session marks are read once per page, and every scene here shares one.
    window.dispatchEvent(new StorageEvent("storage", { key: null }));
    saveLayout(scene.layout);
    installFake(scene);
    render(<App />);

    await STEPS[state]?.();

    const { role, options, text } = KEY[state];
    expect(await screen.findByRole(role, options, { timeout: 3000 })).toBeInTheDocument();
    if (text) expect((await screen.findAllByText(text)).length).toBeGreaterThan(0);
    STATES[state]?.();
    expect(shownText()).not.toMatch(BRAND);
  },
  15_000,
);
