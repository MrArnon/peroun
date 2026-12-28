import { cleanup, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { mentionText } from "../../src/chat/mentions/mentionToken";
import { clearDirty, openFolder, ROOT, resetMocks, settle } from "../explorer/helpers";
import { removePointer } from "./pointer";
import { BOX_AT, dropAt, mountScene, PANE_AT, PANE_ID } from "./scene";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");

beforeEach(() => resetMocks());

afterEach(() => {
  cleanup();
  clearDirty();
  removePointer();
});

test("dropping_on_a_message_box_attaches", async () => {
  const s = mountScene();
  await openFolder("src");
  await dropAt(await s.row("app.ts"), BOX_AT);
  await waitFor(() => expect(s.target.onAttach).toHaveBeenCalled());
  await settle();
  expect(s.target.onAttach).toHaveBeenCalledTimes(1);
  expect(s.target.onAttach).toHaveBeenCalledWith([`${ROOT}/src/app.ts`]);
  expect(s.target.onInsert).not.toHaveBeenCalled();
  expect(s.openFile).not.toHaveBeenCalled();
});

test("shift_inserts_a_mention", async () => {
  const s = mountScene();
  await openFolder("src");
  await dropAt(await s.row("app.ts"), BOX_AT, true);
  await waitFor(() => expect(s.target.onInsert).toHaveBeenCalledTimes(1));
  expect(s.target.onInsert).toHaveBeenLastCalledWith("@src/app.ts ");

  await dropAt(await s.row("my notes.md"), BOX_AT, true);
  await waitFor(() => expect(s.target.onInsert).toHaveBeenCalledTimes(2));
  expect(s.target.onInsert).toHaveBeenLastCalledWith('@"src/my notes.md" ');
  expect(s.target.onAttach).not.toHaveBeenCalled();
});

test("paths_outside_the_session_insert_whole", async () => {
  for (const cwd of ["/fake/elsewhere", "/fake/rep"]) {
    const s = mountScene(cwd);
    await dropAt(await s.row("README.md"), BOX_AT, true);
    await waitFor(() => expect(s.target.onInsert).toHaveBeenCalledTimes(1));
    const whole = `${ROOT}/README.md`;
    expect(s.target.onInsert).toHaveBeenCalledWith(
      `${mentionText({ path: whole, kind: "file" })} `,
    );
    expect(String(vi.mocked(s.target.onInsert).mock.calls[0][0])).toContain(whole);
    expect(s.target.onAttach).not.toHaveBeenCalled();
    cleanup();
    removePointer();
  }
});

test("dropping_on_a_pane_opens_there", async () => {
  const s = mountScene();
  await openFolder("src");
  await dropAt(await s.row("app.ts"), PANE_AT);
  await waitFor(() => expect(s.openFile).toHaveBeenCalled());
  await settle();
  expect(s.openFile).toHaveBeenCalledTimes(1);
  expect(s.openFile).toHaveBeenCalledWith(
    `${ROOT}/src/app.ts`,
    expect.objectContaining({ pane: PANE_ID }),
  );
  expect(s.target.onAttach).not.toHaveBeenCalled();
});

test("folders_do_not_open_in_a_pane", async () => {
  const s = mountScene();
  await openFolder("src");
  await dropAt(await s.row("src"), PANE_AT);
  await settle();
  expect(s.openFile).not.toHaveBeenCalled();
  expect(s.target.onAttach).not.toHaveBeenCalled();
  expect(s.target.onInsert).not.toHaveBeenCalled();

  await dropAt(await s.row("src"), BOX_AT);
  await waitFor(() => expect(s.target.onAttach).toHaveBeenCalledTimes(1));
  expect(s.target.onAttach).toHaveBeenCalledWith([`${ROOT}/src`]);
  expect(s.openFile).not.toHaveBeenCalled();
});
