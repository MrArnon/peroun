import { afterEach, expect, test, vi } from "vitest";

const tauri = vi.hoisted(() => ({ invoke: vi.fn(), listen: vi.fn() }));

vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: tauri.listen }));

import type { FolderEntry, OpenWithOutcome, OutsideFiles } from "../../src/api";
import * as api from "../../src/api";

afterEach(() => vi.clearAllMocks());

async function expectInvoke(run: () => Promise<unknown>, command: string, args?: object) {
  tauri.invoke.mockReset().mockResolvedValue(null);
  await run();
  expect(tauri.invoke).toHaveBeenCalledTimes(1);
  const [name, sent] = tauri.invoke.mock.calls[0] as [string, unknown];
  expect(name).toBe(command);
  if (args === undefined) {
    expect(sent === undefined || JSON.stringify(sent) === "{}", `${command} sends nothing`).toBe(
      true,
    );
  } else {
    expect(sent, command).toStrictEqual(args);
  }
}

const outside: OutsideFiles = { paths: ["/fake/outside/a.txt"], foldersSkipped: 1 };
const outcomes: OpenWithOutcome[] = [
  { outcome: "opened" },
  { outcome: "cancelled" },
  { outcome: "unsupported" },
];
const entry: FolderEntry = { name: "fake.txt", kind: "file", inside: true, repo: false };

test("new_wrappers_invoke_their_commands", async () => {
  await expectInvoke(
    () => api.attachmentAddTreePaths("k-fake-1", ["/fake/work/a.ts", "/fake/work/src"]),
    "attachment_add_tree_paths",
    { key: "k-fake-1", paths: ["/fake/work/a.ts", "/fake/work/src"] },
  );
  await expectInvoke(() => api.outsideFilesTake(), "outside_files_take");
  await expectInvoke(() => api.viewerOpenOutside("/fake/outside/a.txt"), "viewer_open_outside", {
    path: "/fake/outside/a.txt",
  });
  await expectInvoke(() => api.openWithPick("fake-viewer-id"), "open_with_pick", {
    id: "fake-viewer-id",
  });

  tauri.invoke.mockReset().mockResolvedValue(outside);
  await expect(api.outsideFilesTake()).resolves.toEqual(outside);
  for (const answer of outcomes) {
    tauri.invoke.mockReset().mockResolvedValue(answer);
    await expect(api.openWithPick("fake-viewer-id")).resolves.toEqual(answer);
  }
  tauri.invoke.mockReset().mockRejectedValue("Not available yet");
  await expect(api.attachmentAddTreePaths("k-fake-1", [])).rejects.toBe("Not available yet");
  expect(entry.repo).toBe(false);

  let handler: ((e: unknown) => void) | null = null;
  const unlisten = vi.fn();
  tauri.listen.mockReset().mockImplementation((_name: string, cb: (e: unknown) => void) => {
    handler = cb;
    return Promise.resolve(unlisten);
  });
  const heard = vi.fn();
  const stop = api.onOutsideFiles(heard);
  expect(typeof stop).toBe("function");
  expect(tauri.listen).toHaveBeenCalledTimes(1);
  expect(tauri.listen.mock.calls[0]?.[0]).toBe("outside-files");
  await Promise.resolve();
  (handler as ((e: unknown) => void) | null)?.({ event: "outside-files", id: 1, payload: null });
  expect(heard).toHaveBeenCalledTimes(1);
  stop();
  await vi.waitFor(() => expect(unlisten).toHaveBeenCalledTimes(1));
});
