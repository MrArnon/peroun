import { cleanup, fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { TREE_DRAG_START_PX } from "../../src/releaseLimits";
import { clearDirty, item, ROOT, resetMocks, settle } from "../explorer/helpers";
import { capture, dragLabel, pointerDown, pointerMove, pointerUp, removePointer } from "./pointer";
import { mountScene, press, TREE_AT } from "./scene";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");

beforeEach(() => resetMocks());

afterEach(() => {
  cleanup();
  clearDirty();
  removePointer();
});

test("a_press_that_moves_starts_a_drag", async () => {
  expect(TREE_DRAG_START_PX).toBe(6);
  const s = mountScene();
  const readme = await s.row("README.md");

  await press(readme);
  expect(capture.mock.contexts.some((el) => el === readme || item("README.md").contains(el))).toBe(
    true,
  );
  pointerMove(readme, { x: TREE_AT.x + TREE_DRAG_START_PX - 1, y: TREE_AT.y });
  await settle();
  expect(dragLabel("README.md")).toBeNull();
  pointerUp(readme, { x: TREE_AT.x + TREE_DRAG_START_PX - 1, y: TREE_AT.y });
  await settle();
  expect(dragLabel("README.md")).toBeNull();

  await press(readme);
  pointerMove(readme, { x: TREE_AT.x + TREE_DRAG_START_PX, y: TREE_AT.y });
  await settle();
  expect(dragLabel("README.md")).not.toBeNull();
  pointerUp(readme, { x: TREE_AT.x + TREE_DRAG_START_PX, y: TREE_AT.y });
  await settle();
  expect(dragLabel("README.md")).toBeNull();
  expect(s.target.onAttach).not.toHaveBeenCalled();
  expect(s.target.onInsert).not.toHaveBeenCalled();
  expect(s.openFile).not.toHaveBeenCalled();
});

const pos = { clientX: TREE_AT.x, clientY: TREE_AT.y };

function click(el: Element, detail: number) {
  pointerDown(el, TREE_AT);
  fireEvent.mouseDown(el, { button: 0, buttons: 1, detail, ...pos });
  pointerUp(el, TREE_AT);
  fireEvent.mouseUp(el, { button: 0, buttons: 0, detail, ...pos });
  fireEvent.click(el, { button: 0, detail, ...pos });
}

test("a_click_still_opens", async () => {
  const s = mountScene();
  const readme = await s.row("README.md");

  click(readme, 1);
  await settle();
  expect(item("README.md")).toHaveAttribute("aria-selected", "true");
  expect(dragLabel("README.md")).toBeNull();
  expect(s.openFile).not.toHaveBeenCalled();

  click(readme, 2);
  fireEvent.doubleClick(readme, { button: 0, detail: 2, ...pos });
  await settle();
  expect(s.openFile).toHaveBeenCalledTimes(1);
  expect(s.openFile).toHaveBeenCalledWith(`${ROOT}/README.md`, { edit: true });
  expect(dragLabel("README.md")).toBeNull();
  expect(s.target.onAttach).not.toHaveBeenCalled();
});
