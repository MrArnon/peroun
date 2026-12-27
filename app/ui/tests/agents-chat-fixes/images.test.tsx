import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { clearPendingAttachments, pendingAttachments } from "../../src/chat/attachments/pending";
import { ChatView } from "../../src/chat/ChatView";
import { listeners, mocks, resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({ onDragDropEvent: async () => () => {} }),
}));

await import("../../src/api");

const NO_IMAGES = "This agent does not take images";
const KEY = "k-pick";

const attachment = (id: string, kind: "image" | "file") => ({
  id,
  kind,
  name: `${id}.bin`,
  path: `/fake/work/${id}.bin`,
  mediaType: kind === "image" ? "image/png" : null,
  bytes: 4,
  width: null,
  height: null,
  previewDataUrl: null,
});

let seq = 0;
const push = (event: Record<string, unknown>) =>
  act(() => {
    seq += 1;
    listeners.agentEvent?.({ sessionKey: KEY, event: event as never, ...{ seq } });
  });

const ready = (features?: string[]) => ({
  kind: "ready",
  agentSessionId: "fake-agent-session-1",
  model: "",
  permissionMode: "",
  cwd: "/fake/work",
  mcpServers: [],
  slashCommands: [],
  ...(features ? { features } : {}),
});

beforeEach(() => {
  resetApi();
  clearPendingAttachments(KEY);
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
  mocks.attachmentRemove = vi.fn().mockResolvedValue(undefined);
  mocks.attachmentPick = vi
    .fn()
    .mockResolvedValue([
      attachment("att-fake-image", "image"),
      attachment("att-fake-file", "file"),
    ]);
});

afterEach(cleanup);

test("picked_images_are_refused_without_the_images_feature", async () => {
  render(<ChatView sessionKey={KEY} title="Fake chat" cwd="/fake/work" />);
  push(ready([]));
  fireEvent.click(await screen.findByRole("button", { name: "Attach files" }));
  expect((await screen.findAllByText(NO_IMAGES)).length).toBeGreaterThan(0);
  expect(mocks.attachmentRemove).toHaveBeenCalledWith(KEY, "att-fake-image");
  expect(pendingAttachments(KEY).map((a) => a.id)).toEqual(["att-fake-file"]);
});

test("picked_images_are_kept_with_the_images_feature", async () => {
  render(<ChatView sessionKey={KEY} title="Fake chat" cwd="/fake/work" />);
  push(ready(["images"]));
  fireEvent.click(await screen.findByRole("button", { name: "Attach files" }));
  await waitFor(() => expect(pendingAttachments(KEY)).toHaveLength(2));
  expect(mocks.attachmentRemove).not.toHaveBeenCalled();
  expect(screen.queryByText(NO_IMAGES)).toBeNull();
});
