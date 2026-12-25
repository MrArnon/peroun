import { afterEach, expect, test, vi } from "vitest";

const tauri = vi.hoisted(() => ({
  invoke: vi.fn(),
  listen: vi.fn(),
}));

vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: tauri.listen }));

import {
  agentBackgroundTasks,
  agentFork,
  agentPrompt,
  agentRewindFiles,
  agentStopTask,
  attachmentAddImage,
  attachmentAddPaths,
  attachmentPick,
  attachmentRemove,
  gitChanges,
  gitFileDiff,
  ptyOpenShell,
  workspaceFiles,
} from "../../src/api";

afterEach(() => vi.clearAllMocks());

async function expectInvoke(
  run: () => Promise<unknown>,
  answer: unknown,
  command: string,
  args: Record<string, unknown>,
) {
  tauri.invoke.mockReset().mockResolvedValue(answer);
  await run();
  expect(tauri.invoke.mock.calls).toEqual([[command, args]]);
}

test("wrappers_invoke_their_commands", async () => {
  const image = {
    id: "att-1",
    kind: "image",
    name: "alpha.png",
    path: null,
    mediaType: "image/png",
    bytes: 12,
    width: 1,
    height: 1,
    previewDataUrl: null,
  };

  await expectInvoke(() => agentPrompt("k1", "hello"), undefined, "agent_prompt", {
    key: "k1",
    text: "hello",
    uuid: null,
    attachments: [],
  });
  await expectInvoke(
    () => agentPrompt("k1", "hello", { uuid: "uuid-fake-1", attachments: ["att-1", "att-2"] }),
    undefined,
    "agent_prompt",
    { key: "k1", text: "hello", uuid: "uuid-fake-1", attachments: ["att-1", "att-2"] },
  );
  await expectInvoke(
    () => attachmentAddImage("k1", "image/png", "ZmFrZQ==", "alpha.png"),
    image,
    "attachment_add_image",
    { key: "k1", mediaType: "image/png", dataBase64: "ZmFrZQ==", name: "alpha.png" },
  );
  await expectInvoke(
    () => attachmentAddPaths("k1", ["/fake/one.txt", "/fake/dir"]),
    [],
    "attachment_add_paths",
    { key: "k1", paths: ["/fake/one.txt", "/fake/dir"] },
  );
  await expectInvoke(() => attachmentPick("k1"), [], "attachment_pick", { key: "k1" });
  await expectInvoke(() => attachmentRemove("k1", "att-1"), undefined, "attachment_remove", {
    key: "k1",
    id: "att-1",
  });
  await expectInvoke(
    () => agentRewindFiles("k1", "uuid-fake-1"),
    { outcome: "cancelled" },
    "agent_rewind_files",
    { key: "k1", uuid: "uuid-fake-1" },
  );
  await expectInvoke(
    () => agentFork("k1", "uuid-fake-1", true),
    { outcome: "cancelled" },
    "agent_fork",
    { key: "k1", uuid: "uuid-fake-1", rewindFiles: true },
  );
  await expectInvoke(() => agentStopTask("k1", "task-1"), undefined, "agent_stop_task", {
    key: "k1",
    taskId: "task-1",
  });
  await expectInvoke(
    () => agentBackgroundTasks("k1", "toolu_test"),
    true,
    "agent_background_tasks",
    {
      key: "k1",
      toolUseId: "toolu_test",
    },
  );
  await expectInvoke(
    () => agentBackgroundTasks("k1", "tool-use-1"),
    true,
    "agent_background_tasks",
    { key: "k1", toolUseId: "tool-use-1" },
  );
  await expectInvoke(
    () => workspaceFiles("/fake/work", "rea", 50),
    { files: [], truncated: false, repo: true },
    "workspace_files",
    { cwd: "/fake/work", query: "rea", limit: 50 },
  );
  const changes = { repo: true, files: [], ignored: [], truncated: false };
  await expectInvoke(() => gitChanges("/fake/work", null), changes, "git_changes", {
    cwd: "/fake/work",
    paths: null,
  });
  await expectInvoke(() => gitChanges("/fake/work", ["a.txt"]), changes, "git_changes", {
    cwd: "/fake/work",
    paths: ["a.txt"],
  });
  await expectInvoke(
    () => gitFileDiff("/fake/work", "a.txt"),
    { path: "a.txt", status: "modified", binary: false, tooLarge: false, hunks: [] },
    "git_file_diff",
    { cwd: "/fake/work", path: "a.txt" },
  );
  await expectInvoke(
    () => ptyOpenShell("/fake/work", { cols: 80, rows: 24 }),
    "pty-1",
    "pty_open_shell",
    { cwd: "/fake/work", cols: 80, rows: 24 },
  );
  await expectInvoke(() => ptyOpenShell(null, { cols: 100, rows: 30 }), "pty-2", "pty_open_shell", {
    cwd: null,
    cols: 100,
    rows: 30,
  });
});
