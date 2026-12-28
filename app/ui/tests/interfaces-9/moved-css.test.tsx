import { clearMocks } from "@tauri-apps/api/mocks";
import { act, cleanup, render, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { installFake } from "../../src/demo/fake";
import { sceneFor } from "../../src/demo/scenes";
import { STEPS } from "../../src/demo/steps";
import { saveLayout } from "../../src/workspace/store";
import { stubLayout } from "../helpers/editor";
import { stubObservers } from "../media-viewer/helpers";
import { installMatchMedia, tauri } from "../theme/harness";
import {
  cssOrder,
  ENVS,
  gitText,
  gitTree,
  hasCommit,
  hitsOf,
  parseRules,
  type Rule,
  type Tree,
  taskCommits,
  winners,
  worktree,
} from "./cascade";

vi.setConfig({ testTimeout: 120_000 });

const THIS_FILE = "app/ui/tests/interfaces-9/moved-css.test.tsx";

// Before: the tree the task's test commit holds (the commit that added this file until the task
// file records it). After: the task's own commit once recorded, else the working tree.
const trees = (): { before: Tree; after: Tree } | { gone: string } => {
  const { test: testCommit, feat } = taskCommits();
  const added = gitText(["log", "--diff-filter=A", "--format=%H", "--", THIS_FILE]);
  const base = testCommit ?? added?.split("\n").filter(Boolean).pop() ?? null;
  if (feat) {
    if (!hasCommit(feat) || !base || !hasCommit(base)) {
      return { gone: `the recorded commits ${base} and ${feat} are not in this clone` };
    }
    return { before: gitTree(base), after: gitTree(feat) };
  }
  if (base && !hasCommit(base)) throw new Error(`the test commit ${base} is not in this clone`);
  return { before: base ? gitTree(base) : worktree(), after: worktree() };
};

const file = (tree: Tree, rel: string): string => {
  const text = tree.files.get(rel);
  if (text === undefined) throw new Error(`${tree.label} has no app/ui/src/${rel}`);
  return text;
};

const keys = (tree: Tree, rel: string): Rule[] => parseRules(file(tree, rel));

const parts = (rule: Rule) => rule.selector.split(",").map((s) => s.trim());
const any = (rules: Rule[], test: (part: string) => boolean) =>
  rules.some((r) => parts(r).some(test));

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
  vi.unstubAllGlobals();
  delete document.documentElement.dataset.theme;
});

// Rules of `moved`, each taken once from `from`, in `from`'s order; answers what is left.
const takeInOrder = (from: Rule[], moved: Rule[], what: string): string[] => {
  const left = from.map((r) => r.key);
  let last = -1;
  for (const rule of moved) {
    const at = left.indexOf(rule.key, last + 1);
    expect(at, `${what}: ${rule.key} comes from App.css, after the rule before it`).toBeGreaterThan(
      -1,
    );
    left[at] = "";
    last = at;
  }
  return left.filter((k) => k !== "");
};

const TOOL = /^\.tool-(card|row|toggle|summary|status|detail|label|group)/;

test("moved_css_keeps_its_order: the rules move byte for byte", () => {
  const found = trees();
  if ("gone" in found) {
    const now = worktree();
    expect(file(now, "workspace/Workspace.tsx")).toMatch(/import\s+["']\.\/panes\.css["']/);
    expect(now.files.has("chat/tool-card.css"), found.gone).toBe(true);
    return;
  }
  const { before, after } = found;
  expect(before.files.has("chat/tool-card.css"), "the move is this task's").toBe(false);
  expect(before.files.has("workspace/panes.css"), "the move is this task's").toBe(false);

  const app = keys(before, "App.css");
  const extrasBefore = keys(before, "chat/composer-extras.css");
  const extrasAfter = keys(after, "chat/composer-extras.css");
  expect(
    extrasAfter.slice(0, extrasBefore.length).map((r) => r.key),
    "appended",
  ).toEqual(extrasBefore.map((r) => r.key));
  const composer = extrasAfter.slice(extrasBefore.length);
  const tool = keys(after, "chat/tool-card.css");
  const panes = keys(after, "workspace/panes.css");

  expect(
    any(composer, (p) => p.startsWith(".mode-pill")),
    "pills move",
  ).toBe(true);
  expect(
    any(composer, (p) => p.startsWith(".composer-send")),
    "send moves",
  ).toBe(true);
  expect(
    any(composer, (p) => p.startsWith(".composer-stop")),
    "stop moves",
  ).toBe(true);
  expect(any(composer, (p) => p.startsWith(".mode-menu") || p.startsWith(".mode-list"))).toBe(true);
  expect(
    any(tool, (p) => p.startsWith(".tool-card")),
    "tool cards move",
  ).toBe(true);
  expect(any(tool, (p) => TOOL.test(p))).toBe(true);
  expect(
    any(panes, (p) => p === ".panes"),
    "the panes grid moves",
  ).toBe(true);
  expect(
    any(panes, (p) => p === ".pane"),
    "a pane moves",
  ).toBe(true);
  expect(any(panes, (p) => p.includes(".pane-focused"))).toBe(true);
  expect(any(panes, (p) => p.startsWith(".panes[data-count"))).toBe(true);

  for (const [what, moved] of [
    ["composer-extras.css", composer],
    ["tool-card.css", tool],
    ["panes.css", panes],
  ] as const) {
    takeInOrder(app, moved, what);
  }
  const position = (rule: Rule) => app.findIndex((r) => r.key === rule.key);
  const all = [...composer, ...tool, ...panes].sort((x, y) => position(x) - position(y));
  const expected = takeInOrder(app, all, "App.css");
  expect(
    keys(after, "App.css").map((r) => r.key),
    "App.css only loses the moved rules",
  ).toEqual(expected);

  expect(file(after, "chat/ToolCard.tsx")).toMatch(/import\s+["']\.\/tool-card\.css["']/);
  expect(file(after, "workspace/Workspace.tsx")).toMatch(/import\s+["']\.\/panes\.css["']/);
});

const showScene = async (state: string) => {
  const scene = sceneFor(state as Parameters<typeof sceneFor>[0], Date.now());
  for (const [key, value] of Object.entries(scene.storage)) localStorage.setItem(key, value);
  saveLayout(scene.layout);
  installFake(scene);
  render(<App />);
  await act(async () => {});
  await (STEPS as Record<string, (() => Promise<void>) | undefined>)[state]?.();
  await act(async () => {
    await new Promise((r) => setTimeout(r, 100));
  });
};

const subtree = (root: Element | null, depth: number): Element[] => {
  if (!root) return [];
  const out = [root];
  if (depth > 0)
    for (const child of Array.from(root.children)) out.push(...subtree(child, depth - 1));
  return out;
};

const where = (el: Element): string => {
  const names: string[] = [];
  for (let at: Element | null = el; at && at !== document.body; at = at.parentElement) {
    names.unshift(
      `${at.localName}${at.classList.length ? `.${Array.from(at.classList).join(".")}` : ""}`,
    );
  }
  return names.slice(-4).join(" > ");
};

// The composer, a tool card and the panes, with what they hold.
const targets = (): Element[] => [
  ...subtree(document.querySelector(".composer"), 8),
  ...subtree(document.querySelector(".tool-card"), 8),
  ...subtree(document.querySelector(".panes"), 2),
];

const differences = (elements: Element[], before: Rule[], after: Rule[]): string[] => {
  const out: string[] = [];
  for (const theme of ["light", "dark"] as const) {
    document.documentElement.dataset.theme = theme;
    for (const el of elements) {
      const cache = new Map<string, boolean>();
      for (const engaged of [false, true]) {
        const was = hitsOf(el, before, engaged, cache);
        const now = hitsOf(el, after, engaged, cache);
        for (const env of ENVS.filter((e) => e.dark === (theme === "dark"))) {
          const a = winners(was, before, env);
          const b = winners(now, after, env);
          for (const slot of new Set([...a.keys(), ...b.keys()])) {
            if (a.get(slot) === b.get(slot)) continue;
            const state = `${theme}, ${env.width}px${engaged ? ", hovered or focused" : ""}`;
            out.push(`${where(el)} [${state}] ${slot}: ${a.get(slot)} -> ${b.get(slot)}`);
          }
        }
      }
    }
  }
  return out;
};

const sheetRules = (tree: Tree): Rule[] => cssOrder(tree).flatMap((s) => parseRules(s.text));

test("moved_css_keeps_its_order: the scenes keep their computed styles", async () => {
  const found = trees();
  if ("gone" in found) return;
  const order = cssOrder(found.after).map((s) => s.name);
  for (const sheet of ["App.css", "chat/composer-extras.css", "chat/tool-card.css"]) {
    expect(order, `the page loads ${sheet}`).toContain(sheet);
  }
  expect(order).toContain("workspace/panes.css");
  const before = sheetRules(found.before);
  const after = sheetRules(found.after);
  expect(before.length).toBeGreaterThan(100);

  const seen = { composer: 0, tool: 0, panes: 0 };
  for (const state of ["chat", "empty"]) {
    await showScene(state);
    if (state === "chat") {
      await waitFor(
        () => {
          expect(
            document.querySelector(".composer"),
            "the chat scene has a composer",
          ).not.toBeNull();
          expect(
            document.querySelector(".tool-card"),
            "the chat scene has a tool card",
          ).not.toBeNull();
          expect(document.querySelector(".panes"), "the chat scene has panes").not.toBeNull();
        },
        { timeout: 5000 },
      );
    }
    seen.composer += document.querySelectorAll(".composer").length;
    seen.tool += document.querySelectorAll(".tool-card").length;
    seen.panes += document.querySelectorAll(".panes").length;
    const elements = targets();
    const scoped = elements.length > 0 ? elements : subtree(document.body, 5);
    const diff = differences(scoped, before, after);
    expect(diff.slice(0, 25), `${state}: ${diff.length} styles differ`).toEqual([]);
    cleanup();
    await new Promise((r) => setTimeout(r, 0));
    clearMocks();
    localStorage.clear();
  }
  expect(seen.composer).toBeGreaterThan(0);
  expect(seen.tool).toBeGreaterThan(0);
  expect(seen.panes).toBeGreaterThan(0);
});
