import { expect, test } from "vitest";
import { canSplit, initialWorkspace, reduce } from "../../src/workspace/store";

type State = Parameters<typeof reduce>[0];
type Action = Parameters<typeof reduce>[1];
type PaneData = { id: number; tabs: string[]; active: string | null };
type Shape = { panes: PaneData[]; focus: number; nextPane: number };

const pane = (id: number, tabs: string[], active: string | null = tabs[0] ?? null): PaneData => ({
  id,
  tabs,
  active,
});

const ws = (panes: PaneData[], nextPane = 5): State =>
  ({
    ...initialWorkspace(),
    panes: panes.map((p) => ({ ...p, error: null })),
    focus: 0,
    nextPane,
  }) as unknown as State;

const view = (state: State): Shape => state as unknown as Shape;

const move = (tabId: string, paneId: number, index: number) =>
  ({ type: "moveTab", tabId, paneId, index }) as Action;

const split = (tabId: string, paneId: number, side: "left" | "right") =>
  ({ type: "splitWithTab", tabId, paneId, side }) as Action;

// Ids of the first panes equal their positions, so `focus` reads the same as an index or an id.
const focused = (state: State): PaneData | undefined => {
  const { panes, focus } = view(state);
  return panes[focus] ?? panes.find((p) => p.id === focus);
};

const byId = (state: State, id: number) => view(state).panes.find((p) => p.id === id);

test("move_tab_within_and_across_panes", () => {
  const start = ws([pane(0, ["chat:a", "chat:b", "chat:c"], "chat:a"), pane(1, ["chat:d"])]);

  const toEnd = reduce(start, move("chat:a", 0, 2));
  expect(byId(toEnd, 0)?.tabs).toEqual(["chat:b", "chat:c", "chat:a"]);
  expect(byId(toEnd, 0)?.active).toBe("chat:a");
  expect(focused(toEnd)?.id).toBe(0);

  const toFront = reduce(start, move("chat:c", 0, 0));
  expect(byId(toFront, 0)?.tabs).toEqual(["chat:c", "chat:a", "chat:b"]);
  expect(byId(toFront, 0)?.active).toBe("chat:c");

  const activates = reduce(start, move("chat:b", 0, 1));
  expect(activates).not.toBe(start);
  expect(byId(activates, 0)?.tabs).toEqual(["chat:a", "chat:b", "chat:c"]);
  expect(byId(activates, 0)?.active).toBe("chat:b");

  const across = reduce(start, move("chat:a", 1, 0));
  expect(view(across).panes).toHaveLength(2);
  expect(byId(across, 1)?.tabs).toEqual(["chat:a", "chat:d"]);
  expect(byId(across, 1)?.active).toBe("chat:a");
  expect(focused(across)?.id).toBe(1);
  const source = byId(across, 0);
  expect(source?.tabs).toEqual(["chat:b", "chat:c"]);
  expect(source?.tabs).toContain(source?.active);

  const clamped = reduce(start, move("chat:b", 1, 99));
  expect(byId(clamped, 1)?.tabs).toEqual(["chat:d", "chat:b"]);
  expect(byId(clamped, 1)?.active).toBe("chat:b");

  const lonely = ws([pane(0, ["chat:a"]), pane(1, ["chat:d"])]);
  const closed = reduce(lonely, move("chat:a", 1, 1));
  expect(view(closed).panes).toHaveLength(1);
  expect(view(closed).panes[0].id).toBe(1);
  expect(view(closed).panes[0].tabs).toEqual(["chat:d", "chat:a"]);
  expect(view(closed).panes[0].active).toBe("chat:a");
  expect(focused(closed)?.id).toBe(1);
});

test("split_with_tab_on_either_side", () => {
  const start = ws([pane(0, ["chat:a", "chat:b"], "chat:a"), pane(1, ["chat:c"])], 5);
  expect(canSplit(start)).toBe(true);

  const right = reduce(start, split("chat:b", 0, "right"));
  expect(view(right).panes.map((p) => p.id)).toEqual([0, 5, 1]);
  expect(byId(right, 5)?.tabs).toEqual(["chat:b"]);
  expect(byId(right, 5)?.active).toBe("chat:b");
  expect(byId(right, 0)?.tabs).toEqual(["chat:a"]);
  expect(view(right).nextPane).toBe(6);
  expect(focused(right)?.id).toBe(5);

  const left = reduce(start, split("chat:b", 0, "left"));
  expect(view(left).panes.map((p) => p.id)).toEqual([5, 0, 1]);
  expect(byId(left, 5)?.tabs).toEqual(["chat:b"]);
  expect(byId(left, 5)?.active).toBe("chat:b");
  expect(focused(left)?.id).toBe(5);

  const emptied = reduce(right, split("chat:a", 1, "left"));
  expect(view(emptied).panes.map((p) => p.id)).toEqual([5, 6, 1]);
  expect(byId(emptied, 6)?.tabs).toEqual(["chat:a"]);
  expect(view(emptied).nextPane).toBe(7);
  expect(focused(emptied)?.id).toBe(6);

  const full = ws(
    [
      pane(0, ["chat:a", "chat:b"], "chat:a"),
      pane(1, ["chat:c"]),
      pane(2, ["chat:d"]),
      pane(3, ["chat:e"]),
    ],
    4,
  );
  expect(canSplit(full)).toBe(false);
  expect(reduce(full, split("chat:b", 0, "right"))).toBe(full);
  expect(reduce(full, split("chat:b", 3, "left"))).toBe(full);
});

test("drop_on_own_place_or_own_edge_changes_nothing", () => {
  const start = ws([pane(0, ["chat:a", "chat:b"], "chat:a"), pane(1, ["chat:c"])]);
  expect(reduce(start, move("chat:a", 0, 0))).toBe(start);
  expect(reduce(start, move("chat:nope", 1, 0))).toBe(start);
  expect(reduce(start, move("chat:a", 42, 0))).toBe(start);
  expect(reduce(start, split("chat:c", 1, "left"))).toBe(start);
  expect(reduce(start, split("chat:c", 1, "right"))).toBe(start);

  const moved = reduce(start, move("chat:a", 1, 1));
  expect(byId(moved, 1)?.tabs).toEqual(["chat:c", "chat:a"]);
  expect(reduce(moved, move("chat:a", 1, 1))).toBe(moved);

  const only = ws([pane(0, ["chat:a"])], 1);
  expect(reduce(only, move("chat:a", 0, 0))).toBe(only);
  expect(reduce(only, split("chat:a", 0, "left"))).toBe(only);
  expect(reduce(only, split("chat:a", 0, "right"))).toBe(only);
  const far = reduce(only, move("chat:a", 0, 7));
  expect(view(far).panes).toHaveLength(1);
  expect(view(far).panes[0].tabs).toEqual(["chat:a"]);
});
