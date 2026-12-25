import { PhysicalPosition } from "@tauri-apps/api/dpi";
import type { Event } from "@tauri-apps/api/event";
import type { DragDropEvent } from "@tauri-apps/api/webview";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentProps } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Attachment } from "../../src/agent-types";
import * as api from "../../src/api";
import { clearPendingAttachments, setPendingAttachments } from "../../src/chat/attachments/pending";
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

type Props = ComponentProps<typeof Composer>;
type Box = { left: number; top: number; right: number; bottom: number };

const PATHS = ["/fake/drop/notes.txt"];
const ZERO: Box = { left: 0, top: 0, right: 0, bottom: 0 };

const fileAtt = (n: number): Attachment => ({
  id: `att-fake-${n}`,
  kind: "file",
  name: `fake-${n}.txt`,
  path: `/fake/work/fake-${n}.txt`,
  mediaType: null,
  bytes: 10 + n,
  width: null,
  height: null,
  previewDataUrl: null,
});

let rects: { area: Box; text: Box } = { area: ZERO, text: ZERO };

beforeEach(() => {
  dnd.handlers = [];
  clearPendingAttachments("s-1");
  vi.mocked(api.attachmentAddPaths).mockReset().mockResolvedValue([]);
  vi.mocked(api.attachmentPick).mockReset().mockResolvedValue([]);
  vi.mocked(api.attachmentAddImage).mockReset();
  vi.mocked(api.attachmentRemove).mockReset().mockResolvedValue(undefined);
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    const r = this.tagName === "TEXTAREA" ? rects.text : rects.area;
    return {
      ...r,
      x: r.left,
      y: r.top,
      width: r.right - r.left,
      height: r.bottom - r.top,
      toJSON: () => ({}),
    } as DOMRect;
  });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

function mount() {
  const props = {
    sessionKey: "s-1",
    cwd: "/fake/work",
    running: false,
    onSend: vi.fn(),
    onInterrupt: vi.fn(),
  } as unknown as Props;
  return render(<Composer {...props} />);
}

function emit(payload: DragDropEvent) {
  act(() => {
    for (const h of [...dnd.handlers]) h({ event: "tauri://drag-drop", id: 1, payload });
  });
}

test("a_drop_on_the_chip_row_or_toolbar_attaches", async () => {
  rects = {
    area: { left: 100, top: 100, right: 500, bottom: 300 },
    text: { left: 100, top: 200, right: 500, bottom: 250 },
  };
  const { container } = mount();
  await waitFor(() => expect(dnd.handlers.length).toBe(1));
  const at = new PhysicalPosition(300, 120);
  emit({ type: "over", position: at });
  expect(container.querySelector('[data-dropping="true"]')).not.toBeNull();
  emit({ type: "drop", paths: PATHS, position: at });
  await waitFor(() => expect(api.attachmentAddPaths).toHaveBeenCalledWith("s-1", PATHS));
});

test("a_hidden_composer_ignores_drops", async () => {
  rects = { area: ZERO, text: ZERO };
  mount();
  await waitFor(() => expect(dnd.handlers.length).toBe(1));
  emit({ type: "drop", paths: PATHS, position: new PhysicalPosition(0, 0) });
  await act(async () => {});
  expect(api.attachmentAddPaths).not.toHaveBeenCalled();
});

test("a_pasted_image_over_the_limit_is_refused_unread", async () => {
  mount();
  const big = new File([new Uint8Array(5 * 1024 * 1024 + 1)], "huge.png", { type: "image/png" });
  await act(async () => {
    fireEvent.paste(screen.getByRole("textbox", { name: "Message" }), {
      clipboardData: { files: [big], items: [], types: ["Files"], getData: () => "" },
    });
  });
  await waitFor(() =>
    expect(
      screen.getAllByRole("status").some((el) => el.textContent === "Images up to 5 MB."),
    ).toBe(true),
  );
  expect(api.attachmentAddImage).not.toHaveBeenCalled();
});

test("removing_a_chip_keeps_the_focus_in_the_composer", async () => {
  setPendingAttachments("s-1", [fileAtt(1), fileAtt(2)]);
  mount();
  const first = await screen.findByRole("button", { name: "Remove fake-1.txt" });
  const list = screen.getByRole("list", { name: "Attachments" });
  first.focus();
  fireEvent.click(first);
  expect(within(list).getByRole("button", { name: "Remove fake-2.txt" })).toHaveFocus();

  fireEvent.click(within(list).getByRole("button", { name: "Remove fake-2.txt" }));
  expect(screen.getByRole("textbox", { name: "Message" })).toHaveFocus();
  expect(screen.queryByRole("list", { name: "Attachments" })).not.toBeInTheDocument();
});

function pasteFile(file: File) {
  fireEvent.paste(screen.getByRole("textbox", { name: "Message" }), {
    clipboardData: { files: [file], items: [], types: ["Files"], getData: () => "" },
  });
}

test("a_large_pasted_file_that_is_not_an_image_goes_to_the_core", async () => {
  vi.mocked(api.attachmentAddImage).mockRejectedValueOnce(
    new Error("PNG, JPEG, GIF or WebP only."),
  );
  mount();
  const big = new File([new Uint8Array(3)], "huge.txt", { type: "text/plain" });
  Object.defineProperty(big, "size", { value: 5 * 1024 * 1024 + 1 });
  await act(async () => pasteFile(big));
  await waitFor(() =>
    expect(
      screen.getAllByRole("status").some((el) => el.textContent === "PNG, JPEG, GIF or WebP only."),
    ).toBe(true),
  );
  expect(api.attachmentAddImage).toHaveBeenCalledTimes(1);
});

test("an_add_that_lands_after_the_send_is_dropped", async () => {
  let resolve: (l: Attachment[]) => void = () => {};
  vi.mocked(api.attachmentPick).mockReturnValueOnce(
    new Promise((r) => {
      resolve = r;
    }),
  );
  mount();
  fireEvent.click(screen.getByRole("button", { name: "Attach files" }));
  fireEvent.change(screen.getByRole("textbox", { name: "Message" }), {
    target: { value: "fake words" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Send" }));
  await act(async () => resolve([fileAtt(1)]));
  await waitFor(() => expect(api.attachmentRemove).toHaveBeenCalledWith("s-1", "att-fake-1"));
  expect(screen.queryByRole("list", { name: "Attachments" })).not.toBeInTheDocument();
});
