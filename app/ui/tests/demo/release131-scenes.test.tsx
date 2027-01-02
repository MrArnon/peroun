import { invoke } from "@tauri-apps/api/core";
import { clearMocks } from "@tauri-apps/api/mocks";
import { act, cleanup, render, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { installFake } from "../../src/demo/fake";
import { sceneFor } from "../../src/demo/scenes";
import { STEPS } from "../../src/demo/steps";
import { saveLayout } from "../../src/workspace/store";
import { stubLayout } from "../helpers/editor";
import { stubObservers } from "../media-viewer/helpers";
import { installMatchMedia, tauri } from "../theme/harness";

const P14 = ["p14-agent-connection", "p14-side-by-side"] as const;
type P14State = (typeof P14)[number];
type SceneState = Parameters<typeof sceneFor>[0];

type Row = { id: string; command: string; kind: string | null; ready: boolean };
type Seeded = {
  storage: Record<string, string>;
  layout: Parameters<typeof saveLayout>[0];
  accountRows?: Row[];
  ownStatus?: Record<string, unknown>;
};
type Live = { key: string; agentId?: string | null; profileId?: string | null };
type Profile = { id: string; kind: { type: string; agent?: string } };

// Agent programs may show only as commands in code spans; an option cannot hold one.
const BRAND = /claude|anthropic|openai|codex|gemini|copilot|cursor|kimi/i;
const brands = () =>
  within(document.body)
    .queryAllByText(BRAND)
    .filter((el) => el.tagName !== "CODE" && el.tagName !== "OPTION" && !el.closest("code"));

const codeSpans = () =>
  Array.from(document.querySelectorAll("code")).map((c) => (c.textContent ?? "").trim());

const seeded = (state: P14State) =>
  sceneFor(state as unknown as SceneState, Date.now()) as unknown as Seeded;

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

// As demo/main.tsx does: storage cleared, then the scene's storage, layout and fake host.
async function show(state: P14State) {
  const scene = seeded(state);
  localStorage.clear();
  for (const [key, value] of Object.entries(scene.storage)) localStorage.setItem(key, value);
  saveLayout(scene.layout);
  installFake(scene as unknown as Parameters<typeof installFake>[0]);
  const view = render(<App />);
  await act(async () => {});
  await (STEPS as Record<string, (() => Promise<void> | void) | undefined>)[state]?.();
  return { scene, view };
}

const isDefault = (l: Live) => !l.agentId || l.agentId === "claude-code";

test.each([...P14])(
  "scene %s renders with its seeds and unmounts",
  async (state) => {
    const { scene, view } = await show(state);
    expect(Array.isArray(scene.accountRows)).toBe(true);
    expect((scene.accountRows ?? []).length).toBeGreaterThan(0);
    expect(scene.ownStatus && typeof scene.ownStatus === "object").toBe(true);
    expect(await invoke("agents_account_rows")).toEqual(scene.accountRows);

    await waitFor(() => expect(document.body.textContent ?? "").not.toMatch(/Loading/), {
      timeout: 5000,
    });
    if (state === "p14-agent-connection") {
      const profiles = (await invoke("profiles_list")) as Profile[];
      const folders = (scene.accountRows ?? []).filter((r) => r.kind === "folder");
      const agentConnections = profiles.filter((p) => p.kind.type === "agentAccount");
      expect(agentConnections.length).toBeGreaterThan(0);
      for (const p of agentConnections) {
        expect(folders.map((r) => r.id)).toContain(p.kind.agent);
      }
    }
    expect(brands()).toHaveLength(0);

    expect(() => view.unmount()).not.toThrow();
    expect(view.container.childElementCount).toBe(0);
  },
  30_000,
);

test("p14-side-by-side shows four live sessions, one per agent", async () => {
  const { scene } = await show("p14-side-by-side");
  const rows = scene.accountRows ?? [];
  const kindOf = (id: string) => rows.find((r) => r.id === id);
  expect(kindOf("codex-acp")).toMatchObject({ kind: "folder", ready: true });
  expect(kindOf("copilot")).toMatchObject({ kind: "own", ready: true });
  expect(kindOf("gemini")).toMatchObject({ kind: "own", ready: true });
  expect(Object.keys(scene.ownStatus ?? {})).toEqual(expect.arrayContaining(["copilot", "gemini"]));

  const live = (await invoke("agent_list")) as Live[];
  expect(live).toHaveLength(4);
  expect(live.filter(isDefault)).toHaveLength(1);
  expect(
    live
      .filter((l) => !isDefault(l))
      .map((l) => l.agentId)
      .sort(),
  ).toEqual(["codex-acp", "copilot", "gemini"]);
  expect(new Set(live.map((l) => l.key)).size).toBe(4);

  await waitFor(
    () => expect(codeSpans()).toEqual(expect.arrayContaining(["codex-acp", "copilot", "gemini"])),
    { timeout: 5000 },
  );
  expect(brands()).toHaveLength(0);
}, 30_000);
