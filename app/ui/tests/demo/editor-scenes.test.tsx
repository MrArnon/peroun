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
import { DEMO_STATES, EDITOR_STATES, type EditorState, sceneFor } from "../../src/demo/scenes";
import { STEPS } from "../../src/demo/steps";
import { saveLayout } from "../../src/workspace/store";
import { stubLayout } from "../helpers/editor";
import { stubObservers } from "../media-viewer/helpers";
import { installMatchMedia, tauri } from "../theme/harness";

type Key = { role: string; options: ByRoleOptions; text?: string | RegExp };

const KEY: Record<EditorState, Key> = {
  editor: { role: "toolbar", options: { name: "Editor" }, text: /Ln 11, Col \d+ \(16 selected\)/ },
  "editor-conflict": {
    role: "dialog",
    options: { name: "Changes on disk" },
    text: "The file changed on disk",
  },
  "editor-read-only": {
    role: "toolbar",
    options: { name: "notes.ts" },
    text: "Some characters could not be read; editing is off so the file is not damaged",
  },
  "editor-language": { role: "button", options: { name: "1 error, 1 warning" } },
  "editor-consent": { role: "button", options: { name: "Turn on" }, text: "Indexing 40%" },
  "editor-unsaved": { role: "alertdialog", options: { name: "2 files have unsaved changes" } },
  files: { role: "treeitem", options: { name: "beta.ts, M modified, not saved" } },
  "quick-open": { role: "dialog", options: { name: "Quick open" }, text: "5 files" },
  search: { role: "tree", options: { name: "Results" }, text: "Showing the first 2,000 matches" },
  "changes-staged": {
    role: "radio",
    options: { name: /^Staged/, checked: true },
    text: "docs/beta-guide.md",
  },
  "language-settings": {
    role: "button",
    options: { name: "Choose program… for Python" },
    text: "pipx install demo-py-server",
  },
};

const BRAND = /claude|anthropic|openai|codex|gemini|copilot|cursor/i;

const marks = (label: string) => document.querySelectorAll(`[aria-label="${label}"]`).length;

const STATES: Partial<Record<EditorState, () => void>> = {
  editor: () => {
    expect(marks("not saved")).toBeGreaterThanOrEqual(2);
    expect(marks("added")).toBeGreaterThan(0);
    expect(marks("changed")).toBeGreaterThan(0);
  },
  "editor-language": () => {
    expect(document.querySelector(".lsp-hover")?.textContent).toContain("milliseconds");
    expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual(
      expect.arrayContaining([expect.stringContaining("attempts")]),
    );
  },
  "editor-read-only": () => {
    expect(
      screen.getByText("This file is outside the folders Peroun knows; it opens read-only"),
    ).toBeInTheDocument();
  },
  "changes-staged": () => {
    expect(document.querySelector(".changes")?.textContent).toContain("# Retry guide");
  },
  "editor-unsaved": () => {
    expect(screen.getByRole("button", { name: "Save All" })).toBeInTheDocument();
  },
  files: () => {
    expect(screen.getByRole("treeitem", { name: "node_modules, ignored" })).toBeInTheDocument();
    expect(screen.getByRole("treeitem", { name: "alphabet.ts, U untracked" })).toBeInTheDocument();
  },
  "quick-open": () => {
    expect(
      within(screen.getByRole("dialog", { name: "Quick open" })).getAllByRole("option"),
    ).toHaveLength(5);
  },
  search: () => {
    expect(screen.getByRole("button", { name: "Match case" })).toBeInTheDocument();
    expect(screen.getByRole("treeitem", { name: /^data\/retries\.log/ })).toBeInTheDocument();
  },
  "language-settings": () => {
    expect(screen.getByRole("button", { name: "Turn off /work/demo/gamma" })).toBeInTheDocument();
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
  cleanup();
  // Listeners let go after the unmount, which needs the fake host still in place.
  await new Promise((r) => setTimeout(r, 0));
  clearMocks();
  vi.unstubAllGlobals();
});

test("every editor scene is listed in the demo index", () => {
  const ids = DEMO_STATES.map((s) => s.id);
  for (const state of EDITOR_STATES) expect(ids).toContain(state);
});

test.each([...EDITOR_STATES])(
  "scene %s shows its key element",
  async (state) => {
    const scene = sceneFor(state, Date.now());
    saveLayout(scene.layout);
    installFake(scene);
    render(<App />);

    await STEPS[state]?.();

    const { role, options, text } = KEY[state];
    expect(await screen.findByRole(role, options, { timeout: 3000 })).toBeInTheDocument();
    if (text) expect((await screen.findAllByText(text)).length).toBeGreaterThan(0);
    await waitFor(() => STATES[state]?.());
    expect(within(document.body).queryAllByText(BRAND)).toHaveLength(0);
  },
  20_000,
);
