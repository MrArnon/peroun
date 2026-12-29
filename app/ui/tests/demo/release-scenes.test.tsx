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
import { DEMO_STATES, RELEASE_STATES, type ReleaseState, sceneFor } from "../../src/demo/scenes";
import { STEPS } from "../../src/demo/steps";
import { saveLayout } from "../../src/workspace/store";
import { stubLayout } from "../helpers/editor";
import { stubObservers } from "../media-viewer/helpers";
import { installMatchMedia, tauri } from "../theme/harness";

type Key = { role: string; options: ByRoleOptions; text?: string | RegExp };

const KEY: Record<ReleaseState, Key> = {
  "p9-new-session": {
    role: "button",
    options: { name: /^Mode: Plan/ },
    text: "Starting the agent…",
  },
  "p9-slash": { role: "listbox", options: { name: "Slash commands" }, text: /draft-notes/ },
  "p9-two-widths": { role: "menu", options: {}, text: "Large model with a long demo name" },
  "p9-context": { role: "meter", options: { name: "Context window" }, text: "Context 85%" },
  "p9-tools-folded": { role: "button", options: { expanded: false }, text: "+12 −3" },
  "p9-tasks-bar": { role: "button", options: { expanded: true }, text: "2 finished" },
  "p9-find": { role: "textbox", options: { name: "Replace" }, text: "2 of 5" },
  "p9-search": { role: "textbox", options: { name: "Files to include" } },
  "p9-transcript": {
    role: "button",
    options: { name: "Continue in chat" },
    text: "Renamed the test to match what the code does.",
  },
  "p9-new-file": { role: "toolbar", options: { name: "Badge.tsx" }, text: "Not committed yet" },
  "p9-panes": { role: "separator", options: { name: "Resize panes 1 and 2" } },
  "p9-tree-drag": { role: "status", options: {}, text: "Insert as @mention" },
  "p9-nested": {
    role: "treeitem",
    options: { name: "Badge.tsx, U untracked" },
    text: "Not checked: too many repositories",
  },
  "p9-link-menu": { role: "menuitem", options: { name: "Open with…" } },
  "p9-notify": { role: "button", options: { name: "Cancel" }, text: /^Sending in \d…$/ },
  "p9-html-styles": { role: "button", options: { name: "Without its files" } },
};

const BRAND = /claude|anthropic|openai|codex|gemini|copilot|cursor/i;

const STATES: Partial<Record<ReleaseState, () => void>> = {
  "p9-new-session": () => {
    expect(screen.getByRole("button", { name: /^Mode: Plan/ }).title).toBe(
      "Permission mode: Plan. Applies when the agent is ready",
    );
    expect(screen.getByRole("button", { name: /^Model/ })).toBeInTheDocument();
  },
  "p9-slash": () => {
    const list = screen.getByRole("listbox", { name: "Slash commands" });
    expect(within(list).getAllByRole("option")[0].textContent).toContain("demo-tools:draft-notes");
  },
  "p9-two-widths": () => {
    const panes = document.querySelectorAll(".pane");
    expect(panes).toHaveLength(2);
    expect(panes[1].querySelector('[role="menu"]')).not.toBeNull();
  },
  "p9-context": () => {
    expect(screen.getByText("Context 23%")).toBeInTheDocument();
    expect(document.querySelectorAll(".context-bar[data-near]")).toHaveLength(1);
  },
  "p9-tools-folded": () => {
    expect(document.querySelectorAll('.tool-toggle[aria-expanded="false"]')).toHaveLength(3);
    expect(screen.getByText("40 lines")).toBeInTheDocument();
    expect(document.querySelector(".tool-detail")).toBeNull();
  },
  "p9-tasks-bar": () => {
    expect(document.querySelectorAll(".task-chip")).toHaveLength(3);
    expect(document.body.textContent).toContain("Workflow: fixture-sweep");
  },
  "p9-search": () => {
    const include = screen.getByRole("textbox", { name: "Files to include" }) as HTMLInputElement;
    expect(include.value).toBe("");
    expect(include.placeholder).toBe("e.g. src/**/*.ts");
  },
  "p9-transcript": () => {
    expect(screen.getByRole("button", { name: "Open in terminal" })).toBeInTheDocument();
  },
  "p9-panes": () => {
    expect(document.querySelectorAll(".pane")).toHaveLength(3);
    expect(document.activeElement?.getAttribute("role")).toBe("separator");
  },
  "p9-nested": () => {
    expect(screen.getByRole("treeitem", { name: "Button.tsx, M modified" })).toBeInTheDocument();
    expect(screen.getByRole("treeitem", { name: "render.ts, A added" })).toBeInTheDocument();
    expect(screen.getByRole("treeitem", { name: "client.ts" })).toBeInTheDocument();
  },
  "p9-link-menu": () => {
    expect(screen.getAllByRole("menuitem")[0].textContent).toBe("Open in Peroun");
  },
  "p9-notify": () => {
    expect(document.querySelector(".notice")?.textContent).toContain("finished");
    expect(
      screen.getByRole("checkbox", { name: "Also notify while Peroun is in front" }),
    ).not.toBeChecked();
  },
  "p9-html-styles": () => {
    const frame = document.querySelector(".viewer iframe") as HTMLIFrameElement | null;
    expect(frame?.getAttribute("srcdoc")).toContain("letter-spacing");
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
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  delete (navigator as { platform?: string }).platform;
  delete (document as { elementFromPoint?: unknown }).elementFromPoint;
});

test("every release scene is listed in the demo index", () => {
  const ids = DEMO_STATES.map((s) => s.id);
  for (const state of RELEASE_STATES) expect(ids).toContain(state);
});

// The chat scene's links point at these files, so its Files panel lists them.
test("the chat scene's files hold the files its chat names", () => {
  const tree = sceneFor("chat", Date.now()).editor?.tree ?? [];
  expect(tree).toEqual(expect.arrayContaining(["src/config.ts", "scripts/release.sh"]));
});

test("the chat scene runs no task, its tasks variant two", () => {
  const tasksOf = (state: "chat" | "chat-tasks") =>
    (sceneFor(state, Date.now()).history?.["demo-alpha"] ?? []).filter(
      (e) => e.event.kind === "task",
    );
  expect(tasksOf("chat")).toEqual([]);
  expect(DEMO_STATES.map((s) => s.id)).toContain("chat-tasks");
  const alpha = sceneFor("chat-tasks", Date.now()).history?.["demo-alpha"] ?? [];
  const tasks = alpha.flatMap((e) => (e.event.kind === "task" ? [e.event.task.status] : []));
  expect(tasks).toEqual(["running", "completed"]);
  expect(alpha.map((e) => e.seq)).toEqual(alpha.map((_, n) => n + 1));
});

test.each([...RELEASE_STATES])(
  "scene %s shows its key element",
  async (state) => {
    // jsdom lays out nothing, so the drag finds the message box under any point.
    if (state === "p9-tree-drag")
      Object.defineProperty(document, "elementFromPoint", {
        configurable: true,
        value: () => document.querySelector(".composer textarea"),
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
    if (text) expect((await screen.findAllByText(text)).length).toBeGreaterThan(0);
    await waitFor(() => STATES[state]?.());
    expect(within(document.body).queryAllByText(BRAND)).toHaveLength(0);
  },
  30_000,
);
