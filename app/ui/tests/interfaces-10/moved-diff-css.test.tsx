// @ts-expect-error the UI's types leave out Node.js
import { readdirSync, readFileSync } from "node:fs";
import { clearMocks } from "@tauri-apps/api/mocks";
import { act, cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { installFake } from "../../src/demo/fake";
import { sceneFor } from "../../src/demo/scenes";
import { STEPS } from "../../src/demo/steps";
import { saveLayout } from "../../src/workspace/store";
import { stubLayout } from "../helpers/editor";
import {
  cssOrder,
  ENVS,
  gitText,
  gitTree,
  hasCommit,
  hitsOf,
  parseRules,
  ROOT,
  type Rule,
  type Tree,
  winners,
  worktree,
} from "../interfaces-9/cascade";
import { stubObservers } from "../media-viewer/helpers";
import { installMatchMedia, tauri } from "../theme/harness";

vi.setConfig({ testTimeout: 120_000 });

const THIS_FILE = "app/ui/tests/interfaces-10/moved-diff-css.test.tsx";

const taskCommits = (): { test: string | null; feat: string | null } => {
  const dir = `${ROOT}docs/tasks/`;
  const name = (readdirSync(dir) as string[]).find((n) => n.startsWith("P10-T02-"));
  const text: string = name ? readFileSync(`${dir}${name}`, "utf8") : "";
  const field = (key: string) =>
    text.match(new RegExp(`^${key}:\\s*["']?([0-9a-f]{7,40})["']?\\s*$`, "m"))?.[1] ?? null;
  return { test: field("test_commit"), feat: field("feat_commit") };
};

// Before: the tree of the commit that added this file (or the recorded test commit). After: the
// recorded feature commit, else the working tree.
const trees = (): { before: Tree; after: Tree } | { gone: string } => {
  if (gitText(["rev-parse", "--is-shallow-repository"]) === "true") {
    return { gone: "a shallow clone has no history" };
  }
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

const DIFF = /^\.diff(-|\s|$|\[|:)/;
const isDiff = (rule: Rule) =>
  rule.selector
    .split(",")
    .map((s) => s.trim())
    .every((part) => DIFF.test(part));

// From the first `.diff {` to the end of the last diff rule, as App.css held them.
const block = (css: string): string => {
  const start = css.search(/(^|\n)\.diff \{/);
  expect(start, "App.css held the diff rules").toBeGreaterThan(-1);
  const from = css[start] === "\n" ? start + 1 : start;
  const last = css.lastIndexOf('.diff-line mark[data-change="del"]');
  const end = css.indexOf("}", last) + 1;
  return css.slice(from, end);
};

test("moved_diff_css_keeps_its_order: the rules move byte for byte", () => {
  const found = trees();
  if ("gone" in found) {
    const now = worktree();
    expect(now.files.has("ui/diff.css"), found.gone).toBe(true);
    return;
  }
  const { before, after } = found;
  expect(before.files.has("ui/diff.css"), "the move is this task's").toBe(false);
  const was = file(before, "App.css");
  const moved = parseRules(was).filter(isDiff);
  const selectors = moved.map((r) => r.selector);
  for (const name of [
    ".diff",
    ".diff-path",
    ".diff-line",
    ".diff-plain .diff-line",
    ".diff-gutter",
  ]) {
    expect(selectors, name).toContain(name);
  }
  expect(selectors).toContain(".diff-add");
  expect(selectors).toContain(".diff-del");
  expect(selectors.some((s) => s.startsWith(".diff-line mark"))).toBe(true);

  const css = file(after, "ui/diff.css");
  expect(css, "byte for byte, in order").toContain(block(was));
  expect(parseRules(css).map((r) => r.key)).toEqual(moved.map((r) => r.key));
  const left = parseRules(file(after, "App.css")).map((r) => r.key);
  expect(left, "App.css only loses the moved rules").toEqual(
    parseRules(was)
      .filter((r) => !isDiff(r))
      .map((r) => r.key),
  );

  const app = file(after, "App.tsx");
  const appCss = app.search(/import\s+["']\.\/App\.css["'];?/);
  const diffCss = app.search(/import\s+["']\.\/ui\/diff\.css["'];?/);
  expect(appCss).toBeGreaterThan(-1);
  expect(diffCss, "App.tsx imports ui/diff.css").toBeGreaterThan(appCss);
  const between = app
    .slice(appCss, diffCss)
    .split("\n")
    .filter((l) => /^\s*import\s/.test(l));
  expect(between, "right after App.css").toHaveLength(1);
});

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

const showScene = async (state: string) => {
  const scene = sceneFor(state as Parameters<typeof sceneFor>[0], Date.now());
  for (const [key, value] of Object.entries(scene.storage)) localStorage.setItem(key, value);
  saveLayout(scene.layout);
  installFake(scene);
  render(<App />);
  await act(async () => {});
  await (STEPS as Record<string, (() => Promise<void>) | undefined>)[state]?.();
  await act(async () => {
    await new Promise((r) => setTimeout(r, 300));
  });
};

const subtree = (root: Element, depth: number): Element[] => {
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

test("moved_diff_css_keeps_its_order: the chat and changes scenes keep their computed styles", async () => {
  const found = trees();
  if ("gone" in found) return;
  const order = cssOrder(found.after).map((s) => s.name);
  expect(order).toContain("App.css");
  expect(order).toContain("ui/diff.css");
  expect(order.indexOf("ui/diff.css"), "right after App.css").toBe(order.indexOf("App.css") + 1);
  const before = sheetRules(found.before);
  const after = sheetRules(found.after);
  expect(before.length).toBeGreaterThan(100);

  let diffs = 0;
  for (const state of ["chat", "changes"]) {
    await showScene(state);
    const roots = Array.from(document.querySelectorAll(".diff"));
    diffs += roots.length;
    const elements =
      roots.length > 0 ? roots.flatMap((r) => subtree(r, 6)) : subtree(document.body, 5);
    const diff = differences(elements, before, after);
    expect(diff.slice(0, 25), `${state}: ${diff.length} styles differ`).toEqual([]);
    cleanup();
    await new Promise((r) => setTimeout(r, 0));
    clearMocks();
    localStorage.clear();
  }
  expect(diffs, "the scenes show a diff").toBeGreaterThan(0);
});
