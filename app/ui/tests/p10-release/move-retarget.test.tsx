import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { FileOpOutcome, FolderEntry, FolderList } from "../../src/api";
import * as dirty from "../../src/editor/dirty";
import * as editorApi from "../../src/editor/editorApi";
import { forgetEditors } from "../edit-routing/editors";
import { activity, resetEditorApi } from "../edit-routing/helpers";
import { findItem, openFolder, press, select } from "../explorer/helpers";
import { editors, resetEditors } from "../interfaces-10/fake-editor";
import { contextChoose, MOVE_TO } from "../p10-file-actions/support";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetViewerApi, seed, settle, tabTexts, usePlatform } from "../viewer-routing/helpers";
import { resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../edit-routing/helpers")).createEditApiMock());
vi.mock("@tauri-apps/api/event", async (importOriginal) => ({
  ...(await importOriginal<object>()),
  ...(await import("../edit-routing/helpers")).eventMock(),
}));
vi.mock("../../src/editor/editorApi");
vi.mock("../../src/viewer/ViewerSlot", async () =>
  (await import("../interfaces-10/fake-editor")).viewerSlotMock(),
);
vi.mock("../../src/search/SearchSlot", async () =>
  (await import("../edit-routing/helpers")).searchSlotMock(),
);
vi.mock("../../src/quickopen/QuickOpenSlot", async () =>
  (await import("../edit-routing/helpers")).quickOpenSlotMock(),
);

await import("../../src/api");

vi.setConfig({ testTimeout: 20_000 });

const ROOT = "/r";
const BETA = "/r/src/beta.ts";
const MOVED = "/r/lib/beta.ts";
const UNSAVED = "fake unsaved text\n";

const entry = (name: string, kind: "file" | "folder"): FolderEntry => ({
  name,
  kind,
  inside: true,
  repo: false,
});

type Levels = Record<string, FolderEntry[]>;

// The core's listing and its move, over folders the test can change.
function serveDisk(levels: Levels) {
  vi.mocked(editorApi.filesList).mockImplementation((_cwd: string, rel: string) => {
    const entries = levels[rel];
    if (!entries) return Promise.reject(`Fake: no listing for "${rel}"`);
    const list: FolderList = { root: ROOT, entries, total: entries.length, unreadable: 0 };
    return Promise.resolve(list);
  });
  vi.mocked(editorApi.gitStatus).mockResolvedValue({
    repo: false,
    branch: null,
    entries: [],
    truncated: false,
  });
  vi.mocked(editorApi.filesRename).mockImplementation((_cwd, from, to) => {
    const parent = (rel: string) => rel.slice(0, Math.max(0, rel.lastIndexOf("/")));
    const name = (rel: string) => rel.slice(rel.lastIndexOf("/") + 1);
    const moved = levels[parent(from)].find((e) => e.name === name(from));
    if (!moved) return Promise.reject("Fake: nothing to move");
    levels[parent(from)] = levels[parent(from)].filter((e) => e !== moved);
    levels[parent(to)] = [...(levels[parent(to)] ?? []), { ...moved, name: name(to) }];
    // The core answers absolute paths in their plain form.
    const answer: FileOpOutcome = { kind: "done", from: `${ROOT}/${from}`, to: `${ROOT}/${to}` };
    return Promise.resolve(answer);
  });
}

beforeEach(() => {
  resetApi();
  resetViewerApi();
  resetEditorApi();
  resetEditors();
  forgetEditors();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  usePlatform(true);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
  forgetEditors();
  for (const path of [BETA, MOVED]) dirty.drop(path);
});

const editorBox = (path: string) =>
  screen.findByRole("textbox", { name: `Fake editor for ${path}` });

test("a_move_retargets_an_open_editor_end_to_end", async () => {
  serveDisk({
    "": [entry("lib", "folder"), entry("src", "folder")],
    src: [entry("beta.ts", "file")],
    lib: [],
  });
  const [pane] = await seed([{ tabs: ["chat:k1"], active: "chat:k1" }], 0, [["k1", ROOT]]);
  fireEvent.click(activity().getByRole("button", { name: "Files" }));
  await openFolder("src");
  await select("beta.ts");
  press("Enter");

  const box = await editorBox(BETA);
  fireEvent.change(box, { target: { value: UNSAVED } });
  await waitFor(() => expect(dirty.isDirty(BETA)).toBe(true));
  expect(tabTexts(pane as HTMLElement).some((t) => t.includes("beta.ts"))).toBe(true);

  await contextChoose("beta.ts", MOVE_TO);
  const dialog = await screen.findByRole("dialog");
  const listbox = within(dialog).getByRole("listbox");
  const lib = await waitFor(() => {
    const found = within(listbox)
      .queryAllByRole("option")
      .find((o) => /\blib\b/.test(o.textContent ?? ""));
    expect(found).toBeDefined();
    return found as HTMLElement;
  });
  fireEvent.click(lib);

  await waitFor(() =>
    expect(editorApi.filesRename).toHaveBeenCalledWith(ROOT, "src/beta.ts", "lib/beta.ts"),
  );
  const moved = await editorBox(MOVED);
  expect(moved).toHaveValue(UNSAVED);
  expect(screen.queryByRole("textbox", { name: `Fake editor for ${BETA}` })).toBeNull();
  expect(dirty.isDirty(MOVED)).toBe(true);
  expect(dirty.isDirty(BETA)).toBe(false);
  expect(dirty.editorFor(BETA)).toBeNull();
  expect(dirty.unpark(BETA)).toBeNull();
  const texts = tabTexts(pane as HTMLElement);
  expect(texts.filter((t) => t.includes("beta.ts"))).toHaveLength(1);
  expect(editors.props.get(MOVED)?.mode).toBe("edit");

  await openFolder("lib");
  await findItem("beta.ts");
  const rows = screen.getAllByRole("treeitem").map((el) => el.textContent ?? "");
  expect(rows.filter((t) => t.includes("beta.ts"))).toHaveLength(1);
  expect(rows.findIndex((t) => t.includes("beta.ts"))).toBe(
    rows.findIndex((t) => t.includes("lib")) + 1,
  );
  await settle();
  expect(editorApi.filesRename).toHaveBeenCalledTimes(1);
});
