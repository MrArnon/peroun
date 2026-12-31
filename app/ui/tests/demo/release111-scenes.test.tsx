import { emit } from "@tauri-apps/api/event";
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
import { NEEDS_SIGN_IN } from "../../src/demo/release111";
import { DEMO_STATES, P11_STATES, type P11State, sceneFor } from "../../src/demo/scenes";
import { STEPS } from "../../src/demo/steps";
import { saveLayout } from "../../src/workspace/store";
import { stubLayout } from "../helpers/editor";
import { stubObservers } from "../media-viewer/helpers";
import { installMatchMedia, tauri } from "../theme/harness";

type Key = { role: string; options: ByRoleOptions; text?: string | RegExp };

const KEY: Record<P11State, Key> = {
  "p11-sign-in-waiting": {
    role: "button",
    options: { name: "Open the page again" },
    text: "Waiting for you to finish in the browser…",
  },
  "p11-sign-in-code": { role: "textbox", options: { name: "Paste the code" } },
  "p11-sign-in-guide": {
    role: "region",
    options: { name: "Finish signing in" },
    text: "Finish signing in in the terminal",
  },
  "p11-connections": {
    role: "option",
    options: { name: "Subscription account (default agent)", selected: true },
    text: "Signs in to the default agent,",
  },
  "p11-mcp-sign-in": { role: "button", options: { name: `Sign in to ${NEEDS_SIGN_IN}` } },
  "p11-other-folders": {
    role: "button",
    options: { name: "Show all sessions of Other folders" },
    text: "Other folders: 3 hidden",
  },
  "p11-first-start": { role: "heading", options: { name: "No sessions yet" } },
  "p11-activity-menu": { role: "menu", options: { name: "Activity bar buttons" } },
};

// Agent programs may show only as commands in code spans.
const BRAND = /claude|anthropic|openai|codex|gemini|copilot|cursor/i;
const brands = () =>
  within(document.body)
    .queryAllByText(BRAND)
    .filter((el) => el.tagName !== "CODE");

const dialog = () => screen.getByRole("dialog", { name: "Sign in to the agent" });

const STATES: Record<P11State, () => void> = {
  "p11-sign-in-waiting": () => {
    const d = dialog();
    expect(
      within(d).getByRole("button", { name: "The page shows a code instead?" }),
    ).toHaveAttribute("aria-expanded", "false");
    expect(within(d).queryByRole("button", { name: "Copy" })).toBeNull();
    expect(within(d).queryByRole("textbox", { name: "Paste the code" })).toBeNull();
  },
  "p11-sign-in-code": () => {
    const d = dialog();
    expect(within(d).getByRole("button", { name: "Paste" })).toBeEnabled();
    expect(within(d).getByRole("button", { name: "Copy address" })).toBeInTheDocument();
    expect(d.textContent).toContain("https://example.invalid/oauth/authorize?code=demo-only");
    expect(d.textContent).toContain(
      "Press Paste, or paste the code into the field, then press Enter.",
    );
  },
  "p11-sign-in-guide": () => {
    const guide = screen.getByRole("region", { name: "Finish signing in" });
    expect(guide.textContent).toContain("Sign in: demo-agent auth login");
    expect(within(guide).getByRole("textbox", { name: "Paste the code" })).toBeInTheDocument();
    for (const name of ["Show the terminal", "Start again", "Close", "Copy address"])
      expect(within(guide).getByRole("button", { name })).toBeInTheDocument();
    expect(guide.textContent).not.toContain("/login");
    expect(screen.getByRole("tab", { name: /Sign in: demo-agent auth login/ })).toHaveAttribute(
      "aria-selected",
      "true",
    );
  },
  "p11-connections": () => {
    const rows = [...document.querySelectorAll(".profiles-panel li")];
    const row = (name: string) => rows.find((r) => r.textContent?.startsWith(name));
    expect(row("Use my settings")?.querySelector(".account-state")?.textContent).toBe(
      "Signed in (subscription)",
    );
    expect(row("Fresh account")?.querySelector(".account-state")?.textContent).toBe(
      "Not signed in",
    );
    expect(within(row("Fresh account") as HTMLElement).getByRole("button", { name: "Sign in…" }));
    expect(document.querySelector(".profile-form code")?.textContent).toBe("claude");
  },
  "p11-mcp-sign-in": () => {
    const rows = document.querySelector(".mcp-problems") as HTMLElement;
    expect(
      within(rows).getByRole("button", { name: `Reconnect ${PLUGIN_SERVER}` }),
    ).toBeInTheDocument();
    expect(within(rows).queryByRole("button", { name: `Reconnect ${NEEDS_SIGN_IN}` })).toBeNull();
    expect(document.body.textContent).not.toContain("Not checked yet");
  },
  "p11-other-folders": () => {
    expect(screen.getByRole("button", { name: /^Show hidden sessions \(3\)/ })).toBeInTheDocument();
  },
  "p11-first-start": () => {
    expect(screen.getByText("0 sessions")).toBeInTheDocument();
    expect(document.querySelector(".status-error")).toBeNull();
    expect(document.body.textContent).toContain(
      "Sessions you start here or in a terminal show up once they are indexed.",
    );
  },
  "p11-activity-menu": () => {
    const menu = screen.getByRole("menu", { name: "Activity bar buttons" });
    const items = within(menu).getAllByRole("menuitemcheckbox");
    const labelOf = (el: HTMLElement) => {
      const copy = el.cloneNode(true) as HTMLElement;
      for (const mark of copy.querySelectorAll(".explorer-menu-mark")) mark.remove();
      return copy.textContent;
    };
    expect(items.map(labelOf)).toEqual([
      "Sessions",
      "Files",
      "Search",
      "Plugins and MCP",
      "Agent configuration",
      "Settings",
    ]);
    expect(items.map((i) => i.getAttribute("aria-checked"))).toEqual([
      "true",
      "true",
      "false",
      "true",
      "false",
      "true",
    ]);
    expect(items[5]).toHaveAttribute("aria-disabled", "true");
    const bar = screen.getByRole("navigation", { name: "Activity" });
    expect(within(bar).queryByRole("button", { name: "Search" })).toBeNull();
    expect(within(bar).queryByRole("button", { name: "Agent configuration" })).toBeNull();
  },
};

const VIEWS: [P11State, string, () => void][] = [
  [
    "p11-sign-in-code",
    "refused",
    () => {
      const d = dialog();
      expect(within(d).getByRole("alert").textContent).toBe(
        "The agent did not accept the code. It may be mistyped, or older than the page allows. Start again for a new page.",
      );
      expect(within(d).getByRole("button", { name: "Start again" })).toBeInTheDocument();
    },
  ],
  [
    "p11-sign-in-guide",
    "no-login",
    () => {
      const guide = screen.getByRole("region", { name: "Finish signing in" });
      expect(guide.querySelector("p")?.textContent).toBe(
        "In the terminal, type /login and press Enter.",
      );
      expect(within(guide).queryByRole("textbox", { name: "Paste the code" })).toBeNull();
    },
  ],
  [
    "p11-other-folders",
    "settings",
    () => {
      const row = screen.getByRole("button", { name: "Show Other folders" }).closest("li");
      expect(row?.textContent).toContain("3 hidden sessions");
    },
  ],
];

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
  // A sign-in tab's run is kept per connection until its process ends.
  await emit("pty-exit", { id: "demo-sign-in-tab-1", code: 0 }).catch(() => {});
  // An unmounted terminal is parked for TERMINAL_PARK_MS; let it go while the fake host is in place.
  vi.useFakeTimers();
  cleanup();
  vi.runOnlyPendingTimers();
  vi.useRealTimers();
  await new Promise((r) => setTimeout(r, 0));
  clearMocks();
  vi.restoreAllMocks();
  window.history.replaceState(null, "", "/");
});

async function show(state: P11State) {
  const scene = sceneFor(state, Date.now());
  for (const [key, value] of Object.entries(scene.storage)) localStorage.setItem(key, value);
  saveLayout(scene.layout);
  installFake(scene);
  render(<App />);
  await STEPS[state]?.();
}

test("every 1.1.1 scene is listed in the demo index", () => {
  const ids = DEMO_STATES.map((s) => s.id);
  for (const state of P11_STATES) expect(ids).toContain(state);
});

test.each([...P11_STATES])(
  "scene %s shows its key element",
  async (state) => {
    await show(state);
    const { role, options, text } = KEY[state];
    expect((await screen.findAllByRole(role, options, { timeout: 3000 })).length).toBeGreaterThan(
      0,
    );
    if (text)
      expect((await screen.findAllByText(text, { exact: false })).length).toBeGreaterThan(0);
    await waitFor(() => STATES[state]());
    expect(brands()).toHaveLength(0);
  },
  30_000,
);

test.each(VIEWS)(
  "scene %s in its %s view",
  async (state, view, check) => {
    window.history.replaceState(null, "", `/?state=${state}&view=${view}`);
    await show(state);
    await waitFor(check, { timeout: 3000 });
    expect(brands()).toHaveLength(0);
  },
  30_000,
);
