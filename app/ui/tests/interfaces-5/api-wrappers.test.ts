import { afterEach, expect, test, vi } from "vitest";

const tauri = vi.hoisted(() => ({
  invoke: vi.fn(),
  listen: vi.fn(),
}));

vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: tauri.listen }));

import * as api from "../../src/api";
import * as editorApi from "../../src/editor/editorApi";

afterEach(() => vi.clearAllMocks());

async function expectInvoke(run: () => Promise<unknown>, ...call: unknown[]) {
  tauri.invoke.mockReset().mockResolvedValue(null);
  await run();
  expect(tauri.invoke.mock.calls).toStrictEqual([call]);
}

const LAZY = [
  "editorOpen",
  "editorSave",
  "editorCompare",
  "filesList",
  "filesSearch",
  "gitStatus",
  "gitFileDiffSide",
  "lspLanguages",
  "lspFolders",
  "lspSetFolder",
  "lspPickProgram",
  "lspClearProgram",
  "lspOpen",
  "lspChange",
  "lspSave",
  "lspClose",
  "lspHover",
  "lspDefinition",
  "lspComplete",
  "lspResolve",
  "lspRestart",
  "lspOutput",
];

const position = { line: 4, character: 7 };
const query = {
  text: "fake-needle",
  matchCase: true,
  wholeWord: false,
  regex: false,
  include: "src/**",
};
const change = {
  range: { start: { line: 0, character: 0 }, end: { line: 0, character: 3 } },
  text: "fake",
};

test("editor_wrappers_invoke_their_commands", async () => {
  await expectInvoke(() => api.editorDirty(2), "editor_dirty", { count: 2 });
  await expectInvoke(() => api.editorExit(), "editor_exit");

  const e = editorApi;
  await expectInvoke(() => e.editorOpen("v-fake-1"), "editor_open", { id: "v-fake-1" });
  await expectInvoke(() => e.editorSave("v-fake-1", "fake text\n", "f0f0", "crlf"), "editor_save", {
    id: "v-fake-1",
    text: "fake text\n",
    baseHash: "f0f0",
    lineEnds: "crlf",
  });
  await expectInvoke(() => e.editorCompare("v-fake-1", "fake text\n", "lf"), "editor_compare", {
    id: "v-fake-1",
    text: "fake text\n",
    lineEnds: "lf",
  });
  await expectInvoke(() => e.filesList("/fake/repo", "src"), "files_list", {
    cwd: "/fake/repo",
    rel: "src",
  });
  await expectInvoke(() => e.filesSearch("/fake/repo", query), "files_search", {
    cwd: "/fake/repo",
    query,
  });
  await expectInvoke(() => e.gitStatus("/fake/repo"), "git_status", { cwd: "/fake/repo" });
  await expectInvoke(
    () => e.gitFileDiffSide("/fake/repo", "src/alpha.ts", "staged"),
    "git_file_diff_side",
    { cwd: "/fake/repo", path: "src/alpha.ts", side: "staged" },
  );
  await expectInvoke(() => e.lspLanguages(), "lsp_languages");
  await expectInvoke(() => e.lspFolders(), "lsp_folders");
  await expectInvoke(() => e.lspSetFolder("/fake/repo", true), "lsp_set_folder", {
    folder: "/fake/repo",
    on: true,
  });
  await expectInvoke(() => e.lspPickProgram("python"), "lsp_pick_program", { group: "python" });
  await expectInvoke(() => e.lspClearProgram("python"), "lsp_clear_program", {
    group: "python",
  });
  await expectInvoke(() => e.lspOpen("v-fake-1", 1, "fake = 1\n"), "lsp_open", {
    id: "v-fake-1",
    version: 1,
    text: "fake = 1\n",
  });
  await expectInvoke(() => e.lspChange("d-fake-1", 2, [change]), "lsp_change", {
    docId: "d-fake-1",
    version: 2,
    changes: [change],
  });
  await expectInvoke(() => e.lspSave("d-fake-1"), "lsp_save", { docId: "d-fake-1" });
  await expectInvoke(() => e.lspClose("d-fake-1"), "lsp_close", { docId: "d-fake-1" });
  await expectInvoke(() => e.lspHover("d-fake-1", position), "lsp_hover", {
    docId: "d-fake-1",
    position,
  });
  await expectInvoke(() => e.lspDefinition("d-fake-1", position), "lsp_definition", {
    docId: "d-fake-1",
    position,
  });
  await expectInvoke(() => e.lspComplete("d-fake-1", position, "."), "lsp_complete", {
    docId: "d-fake-1",
    position,
    trigger: ".",
  });
  await expectInvoke(() => e.lspComplete("d-fake-1", position, null), "lsp_complete", {
    docId: "d-fake-1",
    position,
    trigger: null,
  });
  await expectInvoke(() => e.lspResolve("d-fake-1", 3), "lsp_resolve", {
    docId: "d-fake-1",
    index: 3,
  });
  await expectInvoke(() => e.lspRestart("d-fake-1"), "lsp_restart", { docId: "d-fake-1" });
  await expectInvoke(() => e.lspOutput("d-fake-1"), "lsp_output", { docId: "d-fake-1" });

  expect(e.DIAGNOSTICS_EVENT).toBe("lsp://diagnostics");
  expect(e.STATUS_EVENT).toBe("lsp://status");
  for (const name of LAZY) {
    expect(typeof (e as unknown as Record<string, unknown>)[name], name).toBe("function");
  }
});

test("initial_api_holds_two_editor_wrappers", () => {
  const initial = api as unknown as Record<string, unknown>;
  for (const name of ["editorDirty", "editorExit"]) {
    expect(typeof initial[name], name).toBe("function");
  }
  for (const name of LAZY) {
    expect(Object.keys(initial), `${name} belongs in editor/editorApi.ts`).not.toContain(name);
  }
});
