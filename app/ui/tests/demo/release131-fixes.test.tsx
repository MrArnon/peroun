// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { invoke } from "@tauri-apps/api/core";
import { clearMocks } from "@tauri-apps/api/mocks";
import { act, cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { installFake } from "../../src/demo/fake";
import { sceneFor } from "../../src/demo/scenes";
import { STEPS } from "../../src/demo/steps";
import { saveLayout } from "../../src/workspace/store";
import { stubLayout } from "../helpers/editor";
import { stubObservers } from "../media-viewer/helpers";
import { installMatchMedia, tauri } from "../theme/harness";

type SceneState = Parameters<typeof sceneFor>[0];
type Scene = Parameters<typeof installFake>[0];
type Status = { state: string };

const scene = (state: string) => sceneFor(state as SceneState, Date.now()) as unknown as Scene;

// Vitest turns imported CSS into an empty module, so the file is read as text.
const css: string = readFileSync(
  fileURLToPath(new URL("../../src/App.css", import.meta.url)),
  "utf8",
).replace(/\/\*[\s\S]*?\*\//g, "");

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

async function show(state: string) {
  const s = scene(state) as Scene & {
    storage: Record<string, string>;
    layout: Parameters<typeof saveLayout>[0];
  };
  for (const [key, value] of Object.entries(s.storage)) localStorage.setItem(key, value);
  saveLayout(s.layout);
  installFake(s);
  const errors = vi.spyOn(console, "error");
  render(<App />);
  await act(async () => {});
  await (STEPS as Record<string, (() => Promise<void>) | undefined>)[state]?.();
  return errors;
}

test("a default-agent connection's status is answered on a scene with no account seed", async () => {
  installFake(scene("chat"));
  expect(((await invoke("account_auth_status", { connection: "inherit" })) as Status).state).toBe(
    "signedIn",
  );
  installFake(scene("p14-agent-connection"));
  expect(((await invoke("account_auth_status", { connection: "inherit" })) as Status).state).toBe(
    "signedOut",
  );
});

test("the guide scene's sign-in tab prints an address the guide can copy", async () => {
  installFake(scene("p14-agent-guide"));
  const tab = (await invoke("account_sign_in_terminal", {
    connection: "demo-agent-folder",
    choiceId: null,
  })) as { ptyId: string };
  const state = (await invoke("account_sign_in_tab_state", { ptyId: tab.ptyId })) as {
    address: string | null;
  };
  expect(state.address).toMatch(/^https:\/\/[^/]+\.test\//);
});

test("the companion scene's form names what the agent needs", async () => {
  await show("p14-needs-codex");
  const select = await screen.findByRole("combobox", { name: "Agent" });
  const hint = document.getElementById(select.getAttribute("aria-describedby") ?? "");
  expect(hint?.textContent).toContain("codex-acp: needs codex");
  expect(within(select).getByRole("option", { name: /^codex-acp/ })).toHaveProperty(
    "disabled",
    true,
  );
}, 30_000);

test("a hint's lines in the connections list are not laid out as rows", () => {
  const rule = [...css.matchAll(/([^{}@]+)\{([^{}]*)\}/g)].find(
    (m) => m[1].trim() === ".settings .profiles-panel .settings-hint li",
  );
  expect(rule?.[2]).toMatch(/display:\s*list-item/);
});
