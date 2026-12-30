import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { installFake } from "../../src/demo/fake";
import { type Release11State, sceneFor } from "../../src/demo/scenes";
import { STEPS } from "../../src/demo/steps";
import { saveLayout } from "../../src/workspace/store";
import { stubLayout } from "../helpers/editor";
import { stubObservers } from "../media-viewer/helpers";
import { installMatchMedia, tauri } from "../theme/harness";

const BRAND = /claude|anthropic|openai|codex|gemini|copilot|cursor/i;

const VIEWS: [Release11State, string, () => void][] = [
  [
    "p10-plan-limits",
    "connections",
    () => {
      const rows = [...document.querySelectorAll(".plan-limits-row")].map((r) => r.textContent);
      expect(rows.filter((r) => r === "Usage-based: no plan limit")).toHaveLength(2);
      expect(
        rows.some((r) => r?.startsWith("Plan limits: 5-hour: 6% left · Weekly: 59% left")),
      ).toBe(true);
      expect(rows.some((r) => r?.includes("Weekly: limit reached"))).toBe(true);
    },
  ],
  [
    "p10-account-sign-in",
    "first-run",
    () => {
      const card = screen.getByRole("region", { name: "Sign in to the agent" });
      for (const name of [
        "Subscription account",
        "Organization account (SSO)",
        "Developer console account",
      ])
        expect(within(card).getByRole("button", { name })).toBeInTheDocument();
      expect(screen.queryByRole("button", { name: "Sign in…" })).toBeNull();
    },
  ],
  [
    "p10-terminal-notify",
    "settings",
    () => {
      const review = screen.getByRole("region", { name: "Review the change" });
      expect(review.textContent).toContain("/home/demo/.agent/settings.json");
      expect(within(review).getByRole("list", { name: "Code changes" }).textContent).toContain(
        "peroun-notify finished",
      );
      expect(within(review).getByRole("button", { name: "Add" })).toBeInTheDocument();
    },
  ],
];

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
  await new Promise((r) => setTimeout(r, 0));
  clearMocks();
  vi.restoreAllMocks();
  window.history.replaceState(null, "", "/");
});

test.each(VIEWS)(
  "scene %s in its %s view",
  async (state, view, check) => {
    window.history.replaceState(null, "", `/?state=${state}&view=${view}`);
    const scene = sceneFor(state, Date.now());
    for (const [key, value] of Object.entries(scene.storage)) localStorage.setItem(key, value);
    saveLayout(scene.layout);
    installFake(scene);
    render(<App />);

    await STEPS[state]?.();

    await waitFor(check, { timeout: 3000 });
    expect(within(document.body).queryAllByText(BRAND)).toHaveLength(0);
  },
  30_000,
);
