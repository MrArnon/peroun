import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as viewerApi from "../../src/viewer/viewerApi";
import { installMatchMedia, tauri } from "../theme/harness";
import {
  fakeFile,
  findLink,
  resetViewerApi,
  say,
  seed,
  tabs,
  usePlatform,
} from "../viewer-routing/helpers";
import { mocks, resetApi } from "../workspace/helpers";
import { forgetEditors } from "./editors";
import { BETA, resetEditorApi } from "./helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("./helpers")).createEditApiMock());
vi.mock("@tauri-apps/api/event", async (importOriginal) => ({
  ...(await importOriginal<object>()),
  ...(await import("./helpers")).eventMock(),
}));
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/viewer/kinds", async (importOriginal) => ({
  ...(await importOriginal<object>()),
  ...(await import("./helpers")).kindsMock(),
}));
vi.mock("../../src/viewer/editing", async () => (await import("./helpers")).kindsMock());

await import("../../src/api");

vi.setConfig({ testTimeout: 20_000 });

const ROWS = "/r/data/rows.csv";

const kindOf = (path: string): "table" | "code" => (path.endsWith(".csv") ? "table" : "code");

beforeEach(() => {
  resetApi();
  resetViewerApi();
  resetEditorApi();
  forgetEditors();
  let probes = 0;
  mocks.viewerOpen = vi.fn((path: string) => {
    probes += 1;
    return Promise.resolve(fakeFile(path, { id: `fake-open-${probes}`, kind: kindOf(path) }));
  });
  vi.mocked(viewerApi.viewerStat).mockReset().mockResolvedValue({ bytes: 12, modifiedMs: 1000 });
  vi.mocked(viewerApi.viewerReveal).mockReset().mockResolvedValue(undefined);
  vi.mocked(viewerApi.viewerQuickLook).mockReset().mockResolvedValue(undefined);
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

const openBeta = async () => {
  const [pane] = await seed([{ tabs: ["chat:k1"], active: "chat:k1" }], 0, [["k1", "/r"]]);
  say("k1", "Look at src/beta.ts:42 for the fake bug.");
  fireEvent.click(await findLink(pane, "src/beta.ts:42"));
  await screen.findByTestId("fake-kind-view", {}, { timeout: 5000 });
  return pane;
};

const toolbar = (name: string) => screen.findByRole("toolbar", { name }, { timeout: 5000 });

const editorShown = async () => {
  const editor = await screen.findByTestId("fake-editor", {}, { timeout: 5000 });
  expect(editor.dataset.path).toBe(BETA);
  expect(editor.dataset.line).toBe("7");
  await waitFor(() => expect(screen.queryByTestId("fake-kind-view")).toBeNull());
};

test("edit_button_switches_the_tab_to_edit_mode", async () => {
  const pane = await openBeta();
  const bar = await toolbar("beta.ts");
  fireEvent.click(within(bar).getByRole("button", { name: "Edit" }));
  await editorShown();
  expect(screen.queryByRole("button", { name: "Edit" })).toBeNull();
  expect(tabs(pane)).toHaveLength(2);

  mocks.viewerPick.mockResolvedValue(fakeFile(ROWS, { id: "fake-pick-1", kind: "table" }));
  act(() => {
    fireEvent.keyDown(document.body, { key: "o", code: "KeyO", metaKey: true });
  });
  const table = await toolbar("rows.csv");
  await within(pane).findByText("Fake table view", {}, { timeout: 5000 });
  expect(within(table).queryByRole("button", { name: "Edit" })).toBeNull();
});

test("edit_key_in_a_viewer_tab", async () => {
  await openBeta();
  await toolbar("beta.ts");
  act(() => {
    fireEvent.keyDown(screen.getByTestId("fake-kind-view"), {
      key: "e",
      code: "KeyE",
      metaKey: true,
    });
  });
  await editorShown();

  cleanup();
  usePlatform(false);
  await openBeta();
  await toolbar("beta.ts");
  act(() => {
    fireEvent.keyDown(screen.getByTestId("fake-kind-view"), {
      key: "e",
      code: "KeyE",
      ctrlKey: true,
    });
  });
  await editorShown();
});
