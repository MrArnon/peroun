import { cleanup, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { clearDirty, openFolder, resetMocks, settle } from "../explorer/helpers";
import { dragLabel, pointerMove, pointerUp, pressEscape, removePointer } from "./pointer";
import { BOX_AT, dragTo, dropAt, mountScene, PANE_AT } from "./scene";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");

beforeEach(() => resetMocks());

afterEach(() => {
  cleanup();
  clearDirty();
  removePointer();
});

const frame = (name: string) => screen.getByTitle(name) as HTMLIFrameElement;

test("frames_take_no_pointer_events_while_dragging", async () => {
  const s = mountScene();
  const readme = await s.row("README.md");
  expect(frame("Fake frame one").style.pointerEvents).toBe("auto");
  expect(frame("Fake frame two").style.pointerEvents).toBe("");

  await dragTo(readme, BOX_AT);
  expect(frame("Fake frame one").style.pointerEvents).toBe("none");
  expect(frame("Fake frame two").style.pointerEvents).toBe("none");

  pointerUp(readme, BOX_AT);
  await settle();
  expect(frame("Fake frame one").style.pointerEvents).toBe("auto");
  expect(frame("Fake frame two").style.pointerEvents).toBe("");

  await dragTo(readme, PANE_AT);
  expect(frame("Fake frame one").style.pointerEvents).toBe("none");
  pressEscape(readme);
  await settle();
  expect(frame("Fake frame one").style.pointerEvents).toBe("auto");
  expect(frame("Fake frame two").style.pointerEvents).toBe("");
});

test("escape_cancels", async () => {
  const s = mountScene();
  await openFolder("src");
  const app = await s.row("app.ts");

  await dragTo(app, BOX_AT);
  expect(dragLabel("app.ts")).not.toBeNull();
  pressEscape(app);
  await settle();
  expect(dragLabel("app.ts")).toBeNull();
  pointerMove(app, BOX_AT);
  pointerUp(app, BOX_AT);
  await settle();

  await dragTo(app, PANE_AT);
  pressEscape(app);
  await settle();
  pointerUp(app, PANE_AT);
  await settle();

  expect(dragLabel("app.ts")).toBeNull();
  expect(s.target.onAttach).not.toHaveBeenCalled();
  expect(s.target.onInsert).not.toHaveBeenCalled();
  expect(s.openFile).not.toHaveBeenCalled();

  await dropAt(app, BOX_AT);
  await waitFor(() => expect(s.target.onAttach).toHaveBeenCalledTimes(1));
});
