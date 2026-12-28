import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Attachment } from "../../src/agent-types";
import type { FolderEntry } from "../../src/api";
import * as api from "../../src/api";
import { clearPendingAttachments, pendingAttachments } from "../../src/chat/attachments/pending";
import { Composer } from "../../src/chat/Composer";
import ExplorerPanel from "../../src/explorer/ExplorerPanel";
import {
  clearDirty,
  findItem,
  openFolder,
  props,
  ROOT,
  resetMocks,
  serve,
  settle,
} from "../explorer/helpers";
import { installPointer, removePointer } from "../p9-tree-drag/pointer";
import { BOX_AT, dropAt } from "../p9-tree-drag/scene";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");

const KEY = "fake-release-session";
const APP = `${ROOT}/src/app.ts`;

const entry = (name: string, kind: "file" | "folder"): FolderEntry => ({
  name,
  kind,
  inside: true,
  repo: false,
});

const attached: Attachment = {
  id: "att-fake-release",
  kind: "file",
  name: "app.ts",
  path: APP,
  mediaType: null,
  bytes: 12,
  width: null,
  height: null,
  previewDataUrl: null,
};

// The real tree beside the real message box; the pointer lands on the box's text area.
function mountBoth() {
  serve({ "": [entry("src", "folder")], src: [entry("app.ts", "file")] });
  render(
    <>
      <ExplorerPanel {...props()} />
      <Composer sessionKey={KEY} cwd={ROOT} onSend={vi.fn()} />
    </>,
  );
  const box = () => screen.getByRole("textbox", { name: "Message" }) as HTMLTextAreaElement;
  let pressed: Element = document.body;
  installPointer((x) => {
    if (x < 100) return pressed;
    if (x >= 200 && x < 300) return box();
    return document.body;
  });
  const row = async (label: string) => {
    pressed = within(await findItem(label)).getAllByText(label)[0];
    return pressed;
  };
  return { box, row };
}

beforeEach(() => {
  resetMocks();
  vi.mocked(api.attachmentAddTreePaths).mockResolvedValue([attached]);
});

afterEach(() => {
  cleanup();
  clearDirty();
  removePointer();
  clearPendingAttachments(KEY);
});

test("a_tree_drop_on_the_composer_attaches_the_file", async () => {
  const s = mountBoth();
  await openFolder("src");
  await dropAt(await s.row("app.ts"), BOX_AT);
  await waitFor(() => expect(api.attachmentAddTreePaths).toHaveBeenCalledTimes(1));
  expect(api.attachmentAddTreePaths).toHaveBeenCalledWith(KEY, [APP]);
  await waitFor(() => expect(pendingAttachments(KEY).map((a) => a.id)).toEqual([attached.id]));
  expect(s.box().value).toBe("");
});

test("a_tree_drop_with_shift_inserts_the_mention_at_the_caret", async () => {
  const s = mountBoth();
  await openFolder("src");
  fireEvent.change(s.box(), { target: { value: "Look at  please" } });
  act(() => {
    s.box().focus();
    s.box().setSelectionRange(8, 8);
  });
  await dropAt(await s.row("app.ts"), BOX_AT, true);
  await waitFor(() => expect(s.box().value).toBe("Look at @src/app.ts  please"));
  expect(s.box().selectionStart).toBe("Look at @src/app.ts ".length);
  await settle();
  expect(api.attachmentAddTreePaths).not.toHaveBeenCalled();
  expect(pendingAttachments(KEY)).toEqual([]);
});
