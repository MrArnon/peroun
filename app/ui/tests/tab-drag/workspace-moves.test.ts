import { expect, test } from "vitest";
import {
  canSplit,
  initialWorkspace,
  layoutOf,
  type Pane,
  reduce,
  type WorkspaceState,
} from "../../src/workspace/store";

const pane = (id: number, tabs: string[], active: string | null = tabs[0] ?? null): Pane => ({
  id,
  tabs,
  active,
  error: null,
});

function ws(panes: Pane[], focus = panes[0].id): WorkspaceState {
  const ids = panes.flatMap((p) => p.tabs);
  return {
    ...initialWorkspace(),
    tabs: ids.map((id) => ({ id, kind: "terminal", ptyId: id, sessionId: id, exited: null })),
    panes,
    focus,
    nextPane: Math.max(...panes.map((p) => p.id)) + 1,
  };
}

test("move_tab_follows_the_rulings_on_a_full_workspace", () => {
  const start = ws([pane(1, ["a", "b", "c"]), pane(2, ["d"])]);

  const within = reduce(start, { type: "moveTab", tabId: "a", paneId: 1, index: 2 });
  expect(within.panes[0]).toMatchObject({ tabs: ["b", "c", "a"], active: "a" });
  expect(within.tabs).toBe(start.tabs);

  const across = reduce(start, { type: "moveTab", tabId: "b", paneId: 2, index: 0 });
  expect(across.panes.map((p) => p.tabs)).toEqual([
    ["a", "c"],
    ["b", "d"],
  ]);
  expect(across.focus).toBe(2);
  expect(across.prevFocus).toBe(1);
  expect(layoutOf(across)).toEqual({
    panes: [
      { tabs: ["a", "c"], active: "a" },
      { tabs: ["b", "d"], active: "b" },
    ],
    focus: 1,
  });

  const negative = reduce(start, { type: "moveTab", tabId: "d", paneId: 1, index: -3 });
  expect(negative.panes.map((p) => p.tabs)).toEqual([["d", "a", "b", "c"]]);
  expect(negative.focus).toBe(1);

  const unfocused = ws([pane(1, ["a", "b"]), pane(2, ["d"])], 2);
  const settled = reduce(unfocused, { type: "moveTab", tabId: "a", paneId: 1, index: 0 });
  expect(settled).not.toBe(unfocused);
  expect(settled.focus).toBe(1);
});

test("split_with_tab_closes_an_emptied_pane_and_keeps_ids_fresh", () => {
  const start = ws([pane(1, ["a"]), pane(2, ["b", "c"])], 1);
  expect(canSplit(start)).toBe(true);

  const split = reduce(start, { type: "splitWithTab", tabId: "a", paneId: 2, side: "right" });
  expect(split.panes.map((p) => p.id)).toEqual([2, 3]);
  expect(split.panes[1]).toMatchObject({ tabs: ["a"], active: "a" });
  expect(split.focus).toBe(3);
  expect(split.nextPane).toBe(4);

  const own = reduce(start, { type: "splitWithTab", tabId: "b", paneId: 2, side: "left" });
  expect(own.panes.map((p) => p.tabs)).toEqual([["a"], ["b"], ["c"]]);
  expect(own.panes[1].id).toBe(3);

  const unknown = reduce(start, { type: "splitWithTab", tabId: "zz", paneId: 2, side: "left" });
  expect(unknown).toBe(start);
  const nowhere = reduce(start, { type: "splitWithTab", tabId: "a", paneId: 9, side: "left" });
  expect(nowhere).toBe(start);
});

test("split_button_rule_shares_can_split", () => {
  let state = ws([pane(1, ["a"])]);
  for (let i = 0; i < 5; i++) state = reduce(state, { type: "split" });
  expect(state.panes).toHaveLength(4);
  expect(canSplit(state)).toBe(false);
});
