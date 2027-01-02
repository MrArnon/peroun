import { clearMocks } from "@tauri-apps/api/mocks";
import { act, cleanup, render, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { installFake } from "../../src/demo/fake";
import { DEMO_STATES, sceneFor } from "../../src/demo/scenes";
import { STEPS } from "../../src/demo/steps";
import { saveLayout } from "../../src/workspace/store";
import { stubLayout } from "../helpers/editor";
import { stubObservers } from "../media-viewer/helpers";
import { installMatchMedia, tauri } from "../theme/harness";

const P14 = ["p14-sign-in-chooser", "p14-agent-guide"] as const;
type P14State = (typeof P14)[number];
type SceneState = Parameters<typeof sceneFor>[0];
type Seeded = { accountRows?: { kind?: string | null }[]; ownStatus?: Record<string, unknown> };

// Agent programs may show only as commands in code spans.
const BRAND = /claude|anthropic|openai|codex|gemini|copilot|cursor|kimi|qwen|opencode/i;
const brands = () =>
  within(document.body)
    .queryAllByText(BRAND)
    .filter((el) => el.tagName !== "CODE");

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

test("both 1.3.1 chooser scenes are listed with their seeds", () => {
  const ids = DEMO_STATES.map((s) => s.id);
  for (const state of P14) {
    expect(ids).toContain(state);
    const scene = sceneFor(state as SceneState, Date.now()) as unknown as Seeded;
    const rows = scene.accountRows ?? [];
    expect(rows.length, `${state} seeds the agent rows`).toBeGreaterThan(0);
    expect(
      rows.map((r) => r.kind),
      `${state} has a folder row`,
    ).toContain("folder");
    expect(typeof scene.ownStatus, `${state} seeds the own rows' status`).toBe("object");
  }
  const chooser = sceneFor("p14-sign-in-chooser" as SceneState, Date.now()) as unknown as Seeded;
  expect((chooser.accountRows ?? []).map((r) => r.kind)).toContain("own");
});

test.each([...P14])(
  "scene %s renders with its seeds and unmounts",
  async (state: P14State) => {
    const scene = sceneFor(state as SceneState, Date.now());
    for (const [key, value] of Object.entries(scene.storage)) localStorage.setItem(key, value);
    saveLayout(scene.layout);
    installFake(scene);
    const errors = vi.spyOn(console, "error");
    const view = render(<App />);
    await (STEPS as Record<string, (() => Promise<void> | void) | undefined>)[state]?.();
    await waitFor(
      () => expect((document.body.textContent ?? "").trim().length).toBeGreaterThan(0),
      {
        timeout: 5000,
      },
    );
    await act(async () => {
      await new Promise((r) => setTimeout(r, 300));
    });
    expect(brands()).toHaveLength(0);
    await act(async () => {
      view.unmount();
      await new Promise((r) => setTimeout(r, 50));
    });
    expect(view.container.innerHTML).toBe("");
    const unmounted = errors.mock.calls.filter((c) => /unmounted/i.test(String(c[0])));
    expect(unmounted).toEqual([]);
  },
  30_000,
);
