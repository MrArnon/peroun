import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ConfigTarget, SettingsEdit } from "../../src/config/types";
import {
  api,
  FOLDER,
  HOOK_ID,
  hasLine,
  hookRow,
  OFF_ID,
  overview,
  pickLevel,
  preview,
  renderEditor,
  reviewDialog,
  saveReview,
  startIfAsked,
  TEXT_MANAGED,
} from "./helpers";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("../../src/config/configApi", async () => (await import("./helpers")).configApiMock());
vi.mock("../../src/config/ConfigDiffSlot", async () => (await import("./helpers")).diffSlotMock());

beforeEach(async () => (await import("./helpers")).resetApi());
afterEach(cleanup);

const WITH_OFF = overview({
  hooks: [hookRow(), hookRow({ id: OFF_ID, on: false, runnable: false })],
});

test("switch_turns_a_hook_off_and_on", async () => {
  const off = await renderEditor({ kind: "switch", hookId: HOOK_ID, on: false }, WITH_OFF);
  await startIfAsked(() => api.configHookSetOn.mock.calls.length > 0, /review|turn off/i);
  expect(api.configHookSetOn).toHaveBeenCalledTimes(1);
  expect(api.configHookSetOn).toHaveBeenCalledWith(HOOK_ID, false);
  expect(within(await reviewDialog()).getByText("Fake review of settings.json")).toBeTruthy();
  await saveReview();
  await waitFor(() => expect(off.onDone).toHaveBeenCalledWith(true));
  cleanup();
  api.configSave.mockClear();

  api.configHookSetOn.mockReset();
  api.configHookSetOn.mockResolvedValue(preview("settings.json", "fake-preview-2"));
  const on = await renderEditor({ kind: "switch", hookId: OFF_ID, on: true }, WITH_OFF);
  await startIfAsked(() => api.configHookSetOn.mock.calls.length > 0, /review|turn on/i);
  expect(api.configHookSetOn).toHaveBeenCalledTimes(1);
  expect(api.configHookSetOn).toHaveBeenCalledWith(OFF_ID, true);
  fireEvent.click(within(await reviewDialog()).getByRole("button", { name: "Fake cancel" }));
  await waitFor(() => expect(on.onDone).toHaveBeenCalledWith(false));
  expect(api.configSave).not.toHaveBeenCalled();
});

test("remove_goes_through_review", async () => {
  const { onDone } = await renderEditor({ kind: "remove", hookId: HOOK_ID });
  await startIfAsked(() => api.configHookRemove.mock.calls.length > 0, /review|remove/i);
  expect(api.configHookRemove).toHaveBeenCalledWith(HOOK_ID);
  expect(api.configSave).not.toHaveBeenCalled();
  await reviewDialog();
  await saveReview();
  await waitFor(() => expect(onDone).toHaveBeenCalledWith(true));
  expect(api.configHookEdit).not.toHaveBeenCalled();
  expect(api.configHookSetOn).not.toHaveBeenCalled();
});

type PreviewCall = [ConfigTarget, SettingsEdit[], string | null];
const previewCalls = () => api.configPreview.mock.calls as PreviewCall[];

test("all_hooks_switch_per_level", async () => {
  const off = await renderEditor({
    kind: "allHooks",
    target: { level: "user", folder: FOLDER },
    off: true,
  });
  pickLevel(/^project/i);
  await startIfAsked(() => previewCalls().length > 0, /^review|turn all hooks off/i);
  const [target, edits] = previewCalls()[0];
  expect(target.level).toBe("project");
  expect(edits).toContainEqual({ op: "set", path: ["disableAllHooks"], value: true });
  await saveReview();
  await waitFor(() => expect(off.onDone).toHaveBeenCalledWith(true));
  cleanup();

  api.configPreview.mockReset();
  api.configSave.mockReset();
  api.configPreview
    .mockResolvedValueOnce(preview("settings.json", "fake-preview-a"))
    .mockResolvedValueOnce(preview("settings.json", "fake-preview-b"));
  api.configSave.mockResolvedValue({ kind: "saved", itemId: "cfg-2" });
  const on = await renderEditor(
    { kind: "allHooks", target: { level: "project", folder: FOLDER }, off: false },
    overview({ allHooksOff: ["managed", "project", "user"] }),
  );
  await waitFor(() => expect(hasLine(TEXT_MANAGED)).toBe(true));
  expect(screen.getAllByText(/managed/i).length).toBeGreaterThan(0);
  await startIfAsked(() => previewCalls().length > 0, /^review|turn hooks back on/i);
  expect(previewCalls()).toHaveLength(1);
  await saveReview("fake-preview-a");
  await waitFor(() => expect(previewCalls()).toHaveLength(2));
  await saveReview("fake-preview-b");
  await waitFor(() => expect(on.onDone).toHaveBeenCalledWith(true));

  const levels = previewCalls().map(([t]) => t.level);
  expect([...levels].sort()).toEqual(["project", "user"]);
  for (const [, edits] of previewCalls()) {
    expect(edits).toEqual([{ op: "remove", path: ["disableAllHooks"] }]);
  }
  expect(levels).not.toContain("managed");
});
