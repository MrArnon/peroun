import { expect, test } from "vitest";
import {
  DRAG_THRESHOLD_PX,
  dropTarget,
  EDGE_FRACTION,
  isNoOp,
  type PaneBox,
  type Rect,
} from "../../src/workspace/tabDrag";

const rect = (left: number, top: number, right: number, bottom: number): Rect => ({
  left,
  top,
  right,
  bottom,
});

const box = (paneId: number, left: number, tabs: string[], withBar = true): PaneBox => ({
  paneId,
  pane: rect(left, 0, left + 400, 300),
  bar: withBar ? rect(left, 0, left + 400, 30) : null,
  tabs: tabs.map((id, i) => ({ id, rect: rect(left + i * 100, 0, left + (i + 1) * 100, 30) })),
});

const boxes: PaneBox[] = [box(1, 0, ["t1", "t2", "t3"]), box(2, 400, ["t4"])];

test("drop_target_geometry", () => {
  expect(DRAG_THRESHOLD_PX).toBe(4);
  expect(EDGE_FRACTION).toBe(0.25);

  expect(dropTarget(40, 15, boxes, "t2", true)).toEqual({ kind: "tab", paneId: 1, index: 0 });
  expect(dropTarget(60, 15, boxes, "t2", true)).toEqual({ kind: "tab", paneId: 1, index: 1 });
  expect(dropTarget(180, 15, boxes, "t2", true)).toEqual({ kind: "tab", paneId: 1, index: 1 });
  expect(dropTarget(260, 15, boxes, "t2", true)).toEqual({ kind: "tab", paneId: 1, index: 2 });
  expect(dropTarget(260, 15, boxes, "t4", true)).toEqual({ kind: "tab", paneId: 1, index: 3 });
  expect(dropTarget(10, 15, boxes, "t2", true)).toEqual({ kind: "tab", paneId: 1, index: 0 });
  expect(dropTarget(430, 15, boxes, "t2", true)).toEqual({ kind: "tab", paneId: 2, index: 0 });
  expect(dropTarget(470, 15, boxes, "t2", true)).toEqual({ kind: "tab", paneId: 2, index: 1 });
  expect(dropTarget(700, 15, boxes, "t4", true)).toEqual({ kind: "tab", paneId: 2, index: 0 });

  expect(dropTarget(99, 150, boxes, "t2", true)).toEqual({
    kind: "edge",
    paneId: 1,
    side: "left",
  });
  expect(dropTarget(300, 150, boxes, "t2", true)).toEqual({
    kind: "edge",
    paneId: 1,
    side: "right",
  });
  expect(dropTarget(200, 150, boxes, "t2", true)).toEqual({ kind: "pane", paneId: 1 });
  expect(dropTarget(100, 150, boxes, "t2", true)).toEqual({ kind: "pane", paneId: 1 });
  expect(dropTarget(299, 150, boxes, "t2", true)).toEqual({ kind: "pane", paneId: 1 });
  expect(dropTarget(400, 150, boxes, "t2", true)).toEqual({
    kind: "edge",
    paneId: 2,
    side: "left",
  });
  expect(dropTarget(799, 150, boxes, "t2", true)).toEqual({
    kind: "edge",
    paneId: 2,
    side: "right",
  });
  expect(dropTarget(600, 150, boxes, "t2", true)).toEqual({ kind: "pane", paneId: 2 });

  expect(dropTarget(99, 150, boxes, "t2", false)).toEqual({ kind: "pane", paneId: 1 });
  expect(dropTarget(300, 150, boxes, "t2", false)).toEqual({ kind: "pane", paneId: 1 });
  expect(dropTarget(750, 150, boxes, "t2", false)).toEqual({ kind: "pane", paneId: 2 });

  const barless = [box(3, 0, [], false)];
  expect(dropTarget(200, 15, barless, "t2", true)).toEqual({ kind: "pane", paneId: 3 });

  expect(dropTarget(800, 150, boxes, "t2", true)).toBeNull();
  expect(dropTarget(200, 300, boxes, "t2", true)).toBeNull();
  expect(dropTarget(-1, 150, boxes, "t2", true)).toBeNull();
  expect(dropTarget(200, 150, [], "t2", true)).toBeNull();
});

test("no_op_targets", () => {
  const panes = [
    { id: 1, tabs: ["t1", "t2", "t3"] },
    { id: 2, tabs: ["t4"] },
  ];
  expect(isNoOp({ kind: "tab", paneId: 1, index: 1 }, "t2", panes)).toBe(true);
  expect(isNoOp({ kind: "tab", paneId: 1, index: 0 }, "t1", panes)).toBe(true);
  expect(isNoOp({ kind: "tab", paneId: 1, index: 2 }, "t3", panes)).toBe(true);
  expect(isNoOp({ kind: "pane", paneId: 1 }, "t2", panes)).toBe(true);
  expect(isNoOp({ kind: "edge", paneId: 2, side: "left" }, "t4", panes)).toBe(true);
  expect(isNoOp({ kind: "edge", paneId: 2, side: "right" }, "t4", panes)).toBe(true);

  expect(isNoOp({ kind: "tab", paneId: 1, index: 0 }, "t2", panes)).toBe(false);
  expect(isNoOp({ kind: "tab", paneId: 1, index: 2 }, "t2", panes)).toBe(false);
  expect(isNoOp({ kind: "tab", paneId: 2, index: 0 }, "t2", panes)).toBe(false);
  expect(isNoOp({ kind: "tab", paneId: 2, index: 1 }, "t4", panes)).toBe(false);
  expect(isNoOp({ kind: "pane", paneId: 2 }, "t2", panes)).toBe(false);
  expect(isNoOp({ kind: "edge", paneId: 1, side: "left" }, "t2", panes)).toBe(false);
  expect(isNoOp({ kind: "edge", paneId: 1, side: "right" }, "t4", panes)).toBe(false);
});
