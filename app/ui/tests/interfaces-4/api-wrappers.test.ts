import { afterEach, expect, test, vi } from "vitest";

const tauri = vi.hoisted(() => ({
  invoke: vi.fn(),
  listen: vi.fn(),
}));

vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: tauri.listen }));

import * as api from "../../src/api";
import * as lazyApi from "../../src/viewer/viewerApi";

afterEach(() => vi.clearAllMocks());

async function expectInvoke(run: () => Promise<unknown>, ...call: unknown[]) {
  tauri.invoke.mockReset().mockResolvedValue(null);
  await run();
  expect(tauri.invoke.mock.calls).toStrictEqual([call]);
}

const LAZY = [
  "viewerOpenRelative",
  "viewerText",
  "viewerBytes",
  "viewerStat",
  "viewerReveal",
  "viewerQuickLook",
  "gitFileDiffFull",
  "tableOpen",
  "tableStatus",
  "tableSelectSheet",
  "tableRows",
  "tableSort",
  "tableSetHeader",
  "tableFind",
  "tableClose",
  "notebookRead",
  "slidesRead",
];

test("viewer_wrappers_invoke_their_commands", async () => {
  await expectInvoke(() => api.viewerOpen("/fake/alpha.ts"), "viewer_open", {
    path: "/fake/alpha.ts",
  });
  await expectInvoke(() => api.viewerPick(), "viewer_pick");
  await expectInvoke(() => api.viewerClose("v-fake-1"), "viewer_close", { id: "v-fake-1" });
  await expectInvoke(() => api.viewerOpenDefault("v-fake-1"), "viewer_open_default", {
    id: "v-fake-1",
  });

  await expectInvoke(
    () => lazyApi.viewerOpenRelative("v-fake-1", "docs/beta.md"),
    "viewer_open_relative",
    { id: "v-fake-1", rel: "docs/beta.md" },
  );
  await expectInvoke(() => lazyApi.viewerText("v-fake-1"), "viewer_text", { id: "v-fake-1" });
  await expectInvoke(() => lazyApi.viewerBytes("v-fake-1"), "viewer_bytes", { id: "v-fake-1" });
  await expectInvoke(() => lazyApi.viewerStat("v-fake-1"), "viewer_stat", { id: "v-fake-1" });
  await expectInvoke(() => lazyApi.viewerReveal("v-fake-1"), "viewer_reveal", { id: "v-fake-1" });
  await expectInvoke(() => lazyApi.viewerQuickLook("v-fake-1"), "viewer_quick_look", {
    id: "v-fake-1",
  });
  await expectInvoke(
    () => lazyApi.gitFileDiffFull("/fake/repo", "src/alpha.ts"),
    "git_file_diff_full",
    { cwd: "/fake/repo", path: "src/alpha.ts" },
  );
  await expectInvoke(() => lazyApi.tableOpen("v-fake-1"), "table_open", { id: "v-fake-1" });
  await expectInvoke(() => lazyApi.tableStatus("t-fake-1"), "table_status", {
    tableId: "t-fake-1",
  });
  await expectInvoke(() => lazyApi.tableSelectSheet("t-fake-1", 2), "table_select_sheet", {
    tableId: "t-fake-1",
    sheet: 2,
  });
  await expectInvoke(() => lazyApi.tableRows("t-fake-1", 400, 200), "table_rows", {
    tableId: "t-fake-1",
    offset: 400,
    limit: 200,
  });
  await expectInvoke(() => lazyApi.tableSort("t-fake-1", 3, true), "table_sort", {
    tableId: "t-fake-1",
    column: 3,
    descending: true,
  });
  await expectInvoke(() => lazyApi.tableSort("t-fake-1", null, false), "table_sort", {
    tableId: "t-fake-1",
    column: null,
    descending: false,
  });
  await expectInvoke(() => lazyApi.tableSetHeader("t-fake-1", false), "table_set_header", {
    tableId: "t-fake-1",
    header: false,
  });
  await expectInvoke(() => lazyApi.tableFind("t-fake-1", "lantern", null, false), "table_find", {
    tableId: "t-fake-1",
    query: "lantern",
    from: null,
    backwards: false,
  });
  await expectInvoke(
    () => lazyApi.tableFind("t-fake-1", "lantern", { row: 7, column: 1 }, true),
    "table_find",
    { tableId: "t-fake-1", query: "lantern", from: { row: 7, column: 1 }, backwards: true },
  );
  await expectInvoke(() => lazyApi.tableClose("t-fake-1"), "table_close", {
    tableId: "t-fake-1",
  });
  await expectInvoke(() => lazyApi.notebookRead("v-fake-2"), "notebook_read", { id: "v-fake-2" });
  await expectInvoke(() => lazyApi.slidesRead("v-fake-3"), "slides_read", { id: "v-fake-3" });

  for (const name of LAZY) {
    expect(typeof (lazyApi as unknown as Record<string, unknown>)[name], name).toBe("function");
  }
});

test("initial_api_holds_four_viewer_wrappers", () => {
  const initial = api as unknown as Record<string, unknown>;
  for (const name of ["viewerOpen", "viewerPick", "viewerClose", "viewerOpenDefault"]) {
    expect(typeof initial[name], name).toBe("function");
  }
  for (const name of LAZY) {
    expect(Object.keys(initial), `${name} belongs in viewer/viewerApi.ts`).not.toContain(name);
  }
});
