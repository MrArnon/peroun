import { afterEach, expect, test, vi } from "vitest";

const tauri = vi.hoisted(() => ({ invoke: vi.fn(), listen: vi.fn() }));

vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: tauri.listen }));

import * as api from "../../src/api";
import * as viewerApi from "../../src/viewer/viewerApi";

afterEach(() => vi.clearAllMocks());

async function expectInvoke(run: () => Promise<unknown>, ...call: unknown[]) {
  tauri.invoke.mockReset().mockResolvedValue(null);
  await run();
  expect(tauri.invoke.mock.calls).toStrictEqual([call]);
}

const LAZY = [
  "viewerChangeRevert",
  "tableFilter",
  "tableQuery",
  "tableQueryStop",
  "queryTool",
  "queryToolPick",
  "queryToolReset",
  "slidesLayout",
  "slidesMedia",
  "viewerPdfCmap",
  "viewerSystemPreview",
];

const change = { oldStart: 4, newStart: 5, fingerprint: "ab".repeat(32) };
const filter = {
  any: "fake",
  columns: [{ column: 2, op: "between" as const, value: "1", value2: "9" }],
};

test("follow_up_wrappers_invoke_their_commands", async () => {
  await expectInvoke(
    () => viewerApi.viewerChangeRevert("v-fake-1", "/fake/repo", change, "cd".repeat(32)),
    "viewer_change_revert",
    { id: "v-fake-1", cwd: "/fake/repo", change, baseHash: "cd".repeat(32) },
  );
  await expectInvoke(() => viewerApi.tableFilter("t-fake-1", filter), "table_filter", {
    tableId: "t-fake-1",
    filter,
  });
  await expectInvoke(() => viewerApi.tableFilter("t-fake-1", null), "table_filter", {
    tableId: "t-fake-1",
    filter: null,
  });
  await expectInvoke(() => viewerApi.tableQuery("t-fake-1", "SELECT 1"), "table_query", {
    tableId: "t-fake-1",
    sql: "SELECT 1",
  });
  await expectInvoke(() => viewerApi.tableQueryStop("t-fake-1"), "table_query_stop", {
    tableId: "t-fake-1",
  });
  await expectInvoke(() => viewerApi.queryTool(), "query_tool");
  await expectInvoke(() => viewerApi.queryToolPick(), "query_tool_pick");
  await expectInvoke(() => viewerApi.queryToolReset(), "query_tool_reset");
  await expectInvoke(() => viewerApi.slidesLayout("v-fake-2"), "slides_layout", { id: "v-fake-2" });
  await expectInvoke(
    () => viewerApi.slidesMedia("v-fake-2", "ppt/media/image1.png"),
    "slides_media",
    {
      id: "v-fake-2",
      part: "ppt/media/image1.png",
    },
  );
  await expectInvoke(() => viewerApi.viewerPdfCmap("UniJIS-UCS2-H"), "viewer_pdf_cmap", {
    name: "UniJIS-UCS2-H",
  });
  await expectInvoke(() => viewerApi.viewerSystemPreview("v-fake-3"), "viewer_system_preview", {
    id: "v-fake-3",
  });
  await expectInvoke(
    () => api.viewerOpenDropped(["/fake/drop/a.csv", "/fake/drop/b.md"]),
    "viewer_open_dropped",
    { paths: ["/fake/drop/a.csv", "/fake/drop/b.md"] },
  );
  const lazy = viewerApi as unknown as Record<string, unknown>;
  for (const name of LAZY) expect(typeof lazy[name], name).toBe("function");
});

test("initial_code_calls_no_follow_up_wrapper", () => {
  const initial = api as unknown as Record<string, unknown>;
  expect(typeof initial.viewerOpenDropped).toBe("function");
  for (const name of LAZY) {
    expect(Object.keys(initial), `${name} belongs in viewer/viewerApi.ts`).not.toContain(name);
  }
});
