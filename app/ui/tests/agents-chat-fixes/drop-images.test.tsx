import { PhysicalPosition } from "@tauri-apps/api/dpi";
import type { Event } from "@tauri-apps/api/event";
import type { DragDropEvent } from "@tauri-apps/api/webview";
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import type { ComponentProps } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import { clearPendingAttachments, pendingAttachments } from "../../src/chat/attachments/pending";
import { Composer } from "../../src/chat/Composer";

const dnd = vi.hoisted(() => ({ handlers: [] as ((e: Event<DragDropEvent>) => void)[] }));

vi.mock("../../src/api");
vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({
    onDragDropEvent: async (handler: (e: Event<DragDropEvent>) => void) => {
      dnd.handlers.push(handler);
      return () => {
        dnd.handlers = dnd.handlers.filter((h) => h !== handler);
      };
    },
  }),
}));

const KEY = "k-drop";
const NO_IMAGES = "This agent does not take images";
const PATHS = ["/fake/drop/notes.txt", "/fake/drop/picture.png"];

const attachment = (id: string, kind: "image" | "file") => ({
  id,
  kind,
  name: `${id}.bin`,
  path: `/fake/drop/${id}.bin`,
  mediaType: kind === "image" ? "image/png" : null,
  bytes: 4,
  width: null,
  height: null,
  previewDataUrl: null,
});

const BOX = {
  left: 0,
  top: 0,
  right: 2000,
  bottom: 2000,
  x: 0,
  y: 0,
  width: 2000,
  height: 2000,
} as DOMRect;

let rectSpy: { mockRestore: () => void } | undefined;

beforeEach(() => {
  dnd.handlers = [];
  clearPendingAttachments(KEY);
  vi.mocked(api.attachmentAddPaths)
    .mockReset()
    .mockResolvedValue([
      attachment("att-fake-dropped-image", "image"),
      attachment("att-fake-dropped-file", "file"),
    ] as never);
  vi.mocked(api.attachmentRemove).mockReset().mockResolvedValue(undefined);
  rectSpy = vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(() => BOX);
});

afterEach(() => {
  cleanup();
  rectSpy?.mockRestore();
});

function mount(features: string[]) {
  const props = {
    sessionKey: KEY,
    cwd: "/fake/work",
    running: false,
    onSend: vi.fn(),
    onInterrupt: vi.fn(),
    features,
  } as unknown as ComponentProps<typeof Composer>;
  render(<Composer {...props} />);
}

async function drop() {
  await waitFor(() => expect(dnd.handlers.length).toBe(1));
  const position = new PhysicalPosition(10, 10);
  act(() => {
    for (const payload of [
      { type: "enter", paths: PATHS, position },
      { type: "over", position },
      { type: "drop", paths: PATHS, position },
    ] as DragDropEvent[])
      for (const h of [...dnd.handlers]) h({ event: "tauri://drag-drop", id: 1, payload });
  });
  await waitFor(() => expect(api.attachmentAddPaths).toHaveBeenCalledWith(KEY, PATHS));
}

test("dropped_images_are_refused_without_the_images_feature", async () => {
  mount([]);
  await drop();
  expect((await screen.findAllByText(NO_IMAGES)).length).toBeGreaterThan(0);
  expect(api.attachmentRemove).toHaveBeenCalledWith(KEY, "att-fake-dropped-image");
  expect(pendingAttachments(KEY).map((a) => a.id)).toEqual(["att-fake-dropped-file"]);
});

test("dropped_images_are_kept_with_the_images_feature", async () => {
  mount(["images"]);
  await drop();
  await waitFor(() => expect(pendingAttachments(KEY)).toHaveLength(2));
  expect(api.attachmentRemove).not.toHaveBeenCalled();
  expect(screen.queryByText(NO_IMAGES)).toBeNull();
});
