import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { dirtyEditor, forgetEditors } from "../edit-routing/editors";
import { BETA, press, resetEditorApi, resetSeen } from "../edit-routing/helpers";
import { installMatchMedia, tauri } from "../theme/harness";
import {
  findLink,
  resetViewerApi,
  say,
  seed,
  shownSlot,
  tabs,
  usePlatform,
} from "../viewer-routing/helpers";
import { mocks, resetApi } from "../workspace/helpers";

const tries = vi.hoisted(() => ({ n: 0 }));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../edit-routing/helpers")).createEditApiMock());
vi.mock("@tauri-apps/api/event", async (importOriginal) => ({
  ...(await importOriginal<object>()),
  ...(await import("../edit-routing/helpers")).eventMock(),
}));
vi.mock("../../src/viewer/ViewerSlot", async () =>
  (await import("../edit-routing/helpers")).viewerSlotMock(),
);
vi.mock("../../src/explorer/ExplorerSlot", async () =>
  (await import("../edit-routing/helpers")).explorerSlotMock(),
);
vi.mock("../../src/search/SearchSlot", async () =>
  (await import("../edit-routing/helpers")).searchSlotMock(),
);
vi.mock("../../src/workspace/edits", async (importOriginal) => {
  tries.n += 1;
  if (tries.n === 1) throw new Error("fake chunk failure");
  return importOriginal();
});
vi.mock("../../src/quickopen/QuickOpenSlot", async () =>
  (await import("../edit-routing/helpers")).quickOpenSlotMock(),
);

await import("../../src/api");

vi.setConfig({ testTimeout: 20_000 });

beforeEach(() => {
  resetApi();
  resetViewerApi();
  resetEditorApi();
  resetSeen();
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
});

test("a_failed_load_of_the_guards_is_tried_again", async () => {
  const [pane] = await seed([{ tabs: ["chat:k1"], active: "chat:k1" }], 0, [["k1", "/r"]]);
  await waitFor(() => expect(mocks.editorDirty).toHaveBeenCalledWith(0));
  expect(tries.n).toBeGreaterThan(1);
  fireEvent.click(tabs(pane)[0]);
  say("k1", "Look at src/beta.ts:42 for the fake bug.");
  fireEvent.click(await findLink(pane, "src/beta.ts:42"));
  await shownSlot(BETA);
  dirtyEditor(BETA);
  press("w", "KeyW", { metaKey: true });
  expect(await screen.findByText("Save changes to beta.ts?")).toBeInTheDocument();
});
