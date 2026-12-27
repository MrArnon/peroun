import { act, cleanup, render, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { EditorProps } from "../../src/editor/types";
import ViewerView from "../../src/viewer/ViewerView";
import * as viewerApi from "../../src/viewer/viewerApi";
import { forgetEditors } from "../edit-routing/editors";
import { resetEditorApi, resetSeen, seen, showFiles, viewerProps } from "../edit-routing/helpers";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetViewerApi, seed, shownSlot, usePlatform } from "../viewer-routing/helpers";
import { resetApi } from "../workspace/helpers";

const editors = vi.hoisted(() => ({ seen: [] as Record<string, unknown>[] }));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../edit-routing/helpers")).createEditApiMock());
vi.mock("@tauri-apps/api/event", async (importOriginal) => ({
  ...(await importOriginal<object>()),
  ...(await import("../edit-routing/helpers")).eventMock(),
}));
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/config/configApi");
vi.mock("../../src/viewer/ViewerSlot", async () =>
  (await import("../edit-routing/helpers")).viewerSlotMock(),
);
vi.mock("../../src/explorer/ExplorerSlot", async () =>
  (await import("../edit-routing/helpers")).explorerSlotMock(),
);
vi.mock("../../src/search/SearchSlot", async () =>
  (await import("../edit-routing/helpers")).searchSlotMock(),
);
vi.mock("../../src/quickopen/QuickOpenSlot", async () =>
  (await import("../edit-routing/helpers")).quickOpenSlotMock(),
);
vi.mock("../../src/viewer/editing", async (importOriginal) => {
  const { lazy } = await import("react");
  function RecordingEditor(props: EditorProps) {
    editors.seen.push(props as unknown as Record<string, unknown>);
    return <div data-testid="recording-editor">{`Recording editor for ${props.path}`}</div>;
  }
  return {
    ...(await importOriginal<object>()),
    EDITOR: lazy(() => Promise.resolve({ default: RecordingEditor })),
  };
});

await import("../../src/api");

vi.setConfig({ testTimeout: 20_000 });

const CONFIG = "/r/.claude/agents/reviewer.md";
const PLAIN = "/r/src/notes.md";

beforeEach(() => {
  resetApi();
  resetViewerApi();
  resetEditorApi();
  resetSeen();
  forgetEditors();
  editors.seen.length = 0;
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  usePlatform(true);
  vi.mocked(viewerApi.viewerStat).mockReset().mockResolvedValue({ bytes: 12, modifiedMs: 1000 });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
  forgetEditors();
});

const editorFor = (path: string) =>
  [...editors.seen].reverse().find((p) => p.path === path) as EditorProps | undefined;

async function openFromTree(path: string, options: Record<string, unknown>) {
  await showFiles();
  await act(async () => {
    seen.explorer?.openFile(path, options);
  });
  const slot = await shownSlot(path);
  expect(slot.dataset.mode).toBe("edit");
  const props = viewerProps(path);
  render(<ViewerView {...props} />);
  await waitFor(() => expect(editorFor(path)).toBeDefined(), { timeout: 5000 });
  return editorFor(path) as EditorProps;
}

test("config_files_open_in_edit_mode", async () => {
  await seed([{ tabs: ["chat:k1"], active: "chat:k1" }], 0, [["k1", "/r"]]);

  const config = await openFromTree(CONFIG, { edit: true, config: true });
  expect(config.path).toBe(CONFIG);
  expect(typeof config.beforeSave).toBe("function");

  const plain = await openFromTree(PLAIN, { edit: true });
  expect(plain.path).toBe(PLAIN);
  expect(plain.beforeSave).toBeUndefined();
});
