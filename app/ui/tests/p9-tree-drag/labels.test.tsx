import { cleanup } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { clearDirty, openFolder, resetMocks, settle } from "../explorer/helpers";
import { dragLabel, pointerMove, pressEscape, removePointer, shift } from "./pointer";
import { BOX_AT, dragTo, ELSEWHERE_AT, mountScene, PANE_AT } from "./scene";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");

beforeEach(() => resetMocks());

afterEach(() => {
  cleanup();
  clearDirty();
  removePointer();
});

const labelText = (name: string) => dragLabel(name)?.textContent ?? "";

test("drop_labels_match_the_action", async () => {
  const s = mountScene();
  await openFolder("src");
  const app = await s.row("app.ts");

  await dragTo(app, BOX_AT);
  expect(labelText("app.ts")).toContain("Attach");
  expect(labelText("app.ts")).not.toContain("Insert as @mention");

  shift(app, true);
  pointerMove(app, { ...BOX_AT, shift: true });
  await settle();
  expect(labelText("app.ts")).toContain("Insert as @mention");

  shift(app, false);
  pointerMove(app, BOX_AT);
  await settle();
  expect(labelText("app.ts")).toContain("Attach");
  expect(labelText("app.ts")).not.toContain("Insert as @mention");

  pointerMove(app, PANE_AT);
  await settle();
  expect(labelText("app.ts")).toContain("Open here");

  pointerMove(app, ELSEWHERE_AT);
  await settle();
  expect(labelText("app.ts")).not.toMatch(/Attach|Insert as @mention|Open here|do not open/);
  pressEscape(app);
  await settle();
  expect(dragLabel("app.ts")).toBeNull();

  const src = await s.row("src");
  await dragTo(src, PANE_AT);
  expect(labelText("src")).toContain("Folders do not open here");
  expect(labelText("src")).not.toMatch(/Open here/);
  pointerMove(src, BOX_AT);
  await settle();
  expect(labelText("src")).toContain("Attach");
  pressEscape(src);
  await settle();

  expect(s.target.onAttach).not.toHaveBeenCalled();
  expect(s.target.onInsert).not.toHaveBeenCalled();
  expect(s.openFile).not.toHaveBeenCalled();
});
