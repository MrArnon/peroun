import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { installFake } from "../../src/demo/fake";
import { DEMO_STATES, sceneFor } from "../../src/demo/scenes";
import { saveLayout } from "../../src/workspace/store";
import { stubLayout } from "../helpers/editor";
import { stubObservers } from "../media-viewer/helpers";
import { installMatchMedia, tauri } from "../theme/harness";

const STATE = "p12-tool-rows";
type SceneState = Parameters<typeof sceneFor>[0];
const BRAND = /claude|anthropic|openai|codex|gemini|copilot|cursor/i;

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
  vi.useFakeTimers();
  cleanup();
  vi.runOnlyPendingTimers();
  vi.useRealTimers();
  await new Promise((r) => setTimeout(r, 0));
  clearMocks();
  vi.restoreAllMocks();
  localStorage.clear();
  window.history.replaceState(null, "", "/");
});

test("the_tool_rows_scene_is_listed", () => {
  const entry = DEMO_STATES.find((s) => s.id === (STATE as SceneState));
  expect(entry?.title.trim().length ?? 0).toBeGreaterThan(0);
  expect(entry?.title ?? "").not.toMatch(BRAND);
});

test("the_tool_rows_scene_shows_linked_rows_and_a_long_name", async () => {
  const scene = sceneFor(STATE as SceneState, Date.now());
  for (const [key, value] of Object.entries(scene.storage)) localStorage.setItem(key, value);
  saveLayout(scene.layout);
  installFake(scene);
  render(<App />);
  await waitFor(
    () => {
      const rows = [...document.querySelectorAll(".tool-row")];
      const linked = (name: string) =>
        rows.filter(
          (r) =>
            r.querySelector(".tool-name")?.textContent === name && r.querySelector(".file-link"),
        );
      expect(linked("Read").length).toBeGreaterThan(0);
      expect(linked("Write").length).toBeGreaterThan(0);
      expect(rows.some((r) => (r.querySelector(".tool-name")?.textContent ?? "").length > 60)).toBe(
        true,
      );
      expect(rows.some((r) => r.querySelector(".tool-counts"))).toBe(true);
    },
    { timeout: 5000 },
  );
  const header = document.querySelector(".chat-header") as HTMLElement;
  expect(within(header).getByText(/./, { selector: ".chat-title" })).toBeInTheDocument();
  expect(
    within(document.body)
      .queryAllByText(BRAND)
      .filter((el) => el.tagName !== "CODE"),
  ).toHaveLength(0);
  expect(screen.queryByRole("alert")).toBeNull();
}, 30_000);
