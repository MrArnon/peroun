import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { FolderEntry } from "../../src/api";
import ExplorerPanel from "../../src/explorer/ExplorerPanel";
import { TREE_DRAG_START_PX } from "../../src/releaseLimits";
import { registerTerminalTarget, terminalTargetsNow } from "../../src/terminalTargets";
import { onRepoChanged, repoChanged } from "../../src/workspace/repoSignal";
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
import {
  dragLabel,
  installPointer,
  pointerDown,
  pointerMove,
  pointerUp,
  removePointer,
} from "../p9-tree-drag/pointer";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");

beforeEach(() => resetMocks());

afterEach(() => {
  cleanup();
  clearDirty();
  removePointer();
  for (const target of terminalTargetsNow()) target.el.remove();
});

test("repo_signal_reaches_its_listeners", () => {
  const heard: string[] = [];
  const listen = (root: string) => onRepoChanged(root, () => heard.push(root));
  const stops = ["/fake/repo", "/fake/repo/web", "/fake", "/fake/repo-other", "/elsewhere"].map(
    listen,
  );
  repoChanged("/fake/repo");
  expect(heard.sort()).toEqual(["/fake", "/fake/repo", "/fake/repo/web"]);

  heard.length = 0;
  repoChanged("/fake/repo/web/src");
  expect(heard.sort(), "roots holding it").toEqual(["/fake", "/fake/repo", "/fake/repo/web"]);

  heard.length = 0;
  stops[0]?.();
  repoChanged("/fake/repo");
  expect(heard.sort(), "a removed listener hears nothing").toEqual(["/fake", "/fake/repo/web"]);
  for (const stop of stops) stop();
  heard.length = 0;
  repoChanged("/fake/repo");
  expect(heard).toEqual([]);
});

test("terminal_targets_register_and_leave", () => {
  expect(terminalTargetsNow()).toEqual([]);
  const a = document.createElement("div");
  const b = document.createElement("div");
  const insertA = vi.fn();
  const insertB = vi.fn();
  const leaveA = registerTerminalTarget(a, insertA);
  const leaveB = registerTerminalTarget(b, insertB);
  const now = terminalTargetsNow();
  expect(now.map((t) => t.el)).toEqual([a, b]);
  now[1]?.onInsert("/fake/repo/x.ts");
  expect(insertB).toHaveBeenCalledWith("/fake/repo/x.ts");
  expect(insertA).not.toHaveBeenCalled();
  leaveA();
  expect(terminalTargetsNow().map((t) => t.el)).toEqual([b]);
  leaveA();
  expect(
    terminalTargetsNow().map((t) => t.el),
    "leaving twice is harmless",
  ).toEqual([b]);
  leaveB();
  expect(terminalTargetsNow()).toEqual([]);
});

const entry = (name: string, kind: "file" | "folder"): FolderEntry =>
  ({ name, kind, inside: true, repo: false }) as FolderEntry;

const TREE_AT = { x: 20, y: 20 };
const TERMINAL_AT = { x: 650, y: 50 };

test("tree_drag_offers_insert_path_over_a_terminal", async () => {
  serve({ "": [entry("src", "folder")], src: [entry("app.ts", "file")] });
  const terminal = document.createElement("div");
  terminal.setAttribute("aria-label", "Fake terminal");
  const screenEl = document.createElement("div");
  terminal.append(screenEl);
  document.body.append(terminal);
  const onInsert = vi.fn();
  const leave = registerTerminalTarget(terminal, onInsert);

  render(<ExplorerPanel {...props()} />);
  await openFolder("src");
  const row = within(await findItem("app.ts")).getAllByText("app.ts")[0] as HTMLElement;
  installPointer((x) => (x < 100 ? row : x >= 600 ? screenEl : document.body));

  pointerDown(row, TREE_AT);
  await import("../../src/workspace/treeDrag/treeDrag");
  await settle();
  pointerMove(row, { x: TREE_AT.x + TREE_DRAG_START_PX * 3, y: TREE_AT.y });
  pointerMove(row, TERMINAL_AT);
  await settle();
  expect(dragLabel("app.ts")?.textContent ?? "").toContain("Insert path");
  pointerUp(row, TERMINAL_AT);
  await settle();
  expect(onInsert).toHaveBeenCalledTimes(1);
  expect(onInsert).toHaveBeenCalledWith(`${ROOT}/src/app.ts`);

  leave();
  pointerDown(row, TREE_AT);
  await settle();
  pointerMove(row, { x: TREE_AT.x + TREE_DRAG_START_PX * 3, y: TREE_AT.y });
  pointerMove(row, TERMINAL_AT);
  await settle();
  expect(dragLabel("app.ts")?.textContent ?? "", "a terminal that left is no target").not.toContain(
    "Insert path",
  );
  pointerUp(row, TERMINAL_AT);
  await settle();
  expect(onInsert).toHaveBeenCalledTimes(1);
  expect(screen.queryByText("Insert path")).toBeNull();
});
