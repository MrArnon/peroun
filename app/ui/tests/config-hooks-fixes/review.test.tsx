import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { HookRun } from "../../src/config/types";
import {
  api,
  deferred,
  FOLDER,
  HOOK_ID,
  hookRun,
  overview,
  preview,
  renderEditor,
  saveReview,
} from "../config-hooks/helpers";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("../../src/config/configApi", async () =>
  (await import("../config-hooks/helpers")).configApiMock(),
);
vi.mock("../../src/config/ConfigDiffSlot", async () =>
  (await import("../config-hooks/helpers")).diffSlotMock(),
);

beforeEach(async () => (await import("../config-hooks/helpers")).resetApi());
afterEach(cleanup);

test("a_failed_later_preview_still_reports_the_save", async () => {
  api.configPreview.mockReset();
  api.configPreview
    .mockResolvedValueOnce(preview("settings.json", "fake-preview-a"))
    .mockRejectedValueOnce(new Error("fake: the second level cannot be read"));
  const { onDone } = await renderEditor(
    { kind: "allHooks", target: { level: "project", folder: FOLDER }, off: false },
    overview({ allHooksOff: ["project", "user"] }),
  );
  fireEvent.click(screen.getByRole("button", { name: /^review/i }));
  await saveReview("fake-preview-a");
  await screen.findByRole("alert");
  expect(onDone).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Done" }));
  expect(onDone).toHaveBeenCalledWith(true);
});

test("a_failed_first_preview_offers_no_done", async () => {
  api.configPreview.mockReset();
  api.configPreview.mockRejectedValue(new Error("fake: cannot be read"));
  await renderEditor(
    { kind: "allHooks", target: { level: "project", folder: FOLDER }, off: false },
    overview({ allHooksOff: ["project", "user"] }),
  );
  fireEvent.click(screen.getByRole("button", { name: /^review/i }));
  await screen.findByRole("alert");
  expect(screen.queryByRole("button", { name: "Done" })).toBeNull();
});

test("the_run_status_is_one_element_whose_text_changes", async () => {
  const pending = deferred<HookRun | null>();
  api.configHookRun.mockReturnValue(pending.promise);
  await renderEditor({ kind: "run", hookId: HOOK_ID });
  const run = await screen.findByRole("button", { name: /^run$/i });
  await waitFor(() => expect(run).toBeEnabled());
  const status = screen.getByRole("status");
  fireEvent.click(run);
  await waitFor(() => expect(status).toHaveTextContent("Running…"));
  pending.resolve(hookRun({ outcome: "blocks", code: 2 }));
  await waitFor(() => expect(status).toHaveTextContent("Blocks; the agent sees the error output"));
  expect(screen.getByRole("status")).toBe(status);
});
