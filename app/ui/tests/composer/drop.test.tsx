import { PhysicalPosition } from "@tauri-apps/api/dpi";
import type { Event } from "@tauri-apps/api/event";
import type { DragDropEvent } from "@tauri-apps/api/webview";
import { act, cleanup, render, waitFor } from "@testing-library/react";
import type { ComponentProps } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import { clearPendingAttachments } from "../../src/chat/attachments/pending";
import { Composer } from "../../src/chat/Composer";

const dnd = vi.hoisted(() => ({
  handlers: [] as ((e: Event<DragDropEvent>) => void)[],
  unlisten: [] as ReturnType<typeof vi.fn>[],
}));

vi.mock("../../src/api");
vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({
    onDragDropEvent: async (handler: (e: Event<DragDropEvent>) => void) => {
      dnd.handlers.push(handler);
      const off = vi.fn(() => {
        dnd.handlers = dnd.handlers.filter((h) => h !== handler);
      });
      dnd.unlisten.push(off);
      return off;
    },
  }),
}));

type Props = ComponentProps<typeof Composer>;

const PATHS = ["/fake/drop/notes.txt", "/fake/drop/picture.png"];
const BOX_1 = { left: 100, top: 100, right: 500, bottom: 200 };
const BOX_2 = { left: 100, top: 300, right: 500, bottom: 400 };

function rectOf(r: { left: number; top: number; right: number; bottom: number }): DOMRect {
  const width = r.right - r.left;
  const height = r.bottom - r.top;
  return { ...r, x: r.left, y: r.top, width, height, toJSON: () => ({}) } as DOMRect;
}

function composer(key: string, box: typeof BOX_1) {
  const props = {
    sessionKey: key,
    cwd: "/fake/work",
    running: false,
    onSend: vi.fn(),
    onInterrupt: vi.fn(),
  } as unknown as Props;
  return (
    <div data-session={key} data-fake-rect={JSON.stringify(box)}>
      <Composer {...props} />
    </div>
  );
}

function emit(payload: DragDropEvent) {
  act(() => {
    for (const h of [...dnd.handlers]) h({ event: "tauri://drag-drop", id: 1, payload });
  });
}

const at = (x: number, y: number) => new PhysicalPosition(x, y);

let ratio: PropertyDescriptor | undefined;
let rectSpy: { mockRestore: () => void } | undefined;
let agent: { mockReturnValue: (v: string) => unknown; mockRestore: () => void } | undefined;
const WINDOWS = "Mozilla/5.0 (Windows NT 10.0; Fake)";

beforeEach(() => {
  dnd.handlers = [];
  dnd.unlisten = [];
  for (const key of ["s-1", "s-2"]) clearPendingAttachments(key);
  vi.mocked(api.attachmentAddPaths).mockReset().mockResolvedValue([]);
  vi.mocked(api.attachmentPick).mockReset().mockResolvedValue([]);
  vi.mocked(api.attachmentAddImage).mockReset();
  vi.mocked(api.attachmentRemove).mockReset().mockResolvedValue(undefined);
  ratio = Object.getOwnPropertyDescriptor(window, "devicePixelRatio");
  Object.defineProperty(window, "devicePixelRatio", { configurable: true, value: 2 });
  agent = vi.spyOn(navigator, "userAgent", "get").mockReturnValue(WINDOWS);
  rectSpy = vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (
    this: Element,
  ) {
    const host = this.closest("[data-fake-rect]");
    if (!host) return rectOf({ left: 0, top: 0, right: 0, bottom: 0 });
    return rectOf(JSON.parse(host.getAttribute("data-fake-rect") as string));
  });
});

afterEach(() => {
  cleanup();
  rectSpy?.mockRestore();
  agent?.mockRestore();
  if (ratio) Object.defineProperty(window, "devicePixelRatio", ratio);
  else delete (window as { devicePixelRatio?: number }).devicePixelRatio;
});

async function mountOne() {
  const view = render(composer("s-1", BOX_1));
  await waitFor(() => expect(dnd.handlers.length).toBe(1));
  return view;
}

test("drop_inside_the_box_attaches", async () => {
  await mountOne();
  emit({ type: "enter", paths: PATHS, position: at(600, 300) });
  emit({ type: "over", position: at(600, 300) });
  emit({ type: "drop", paths: PATHS, position: at(600, 300) });
  await waitFor(() => expect(api.attachmentAddPaths).toHaveBeenCalledWith("s-1", PATHS));
  expect(api.attachmentAddPaths).toHaveBeenCalledTimes(1);
});

test("drop_positions_are_css_pixels_outside_windows", async () => {
  for (const ua of ["Mozilla/5.0 (Macintosh; Fake)", "Mozilla/5.0 (X11; Linux x86_64; Fake)"]) {
    agent?.mockReturnValue(ua);
    const view = await mountOne();
    emit({ type: "drop", paths: PATHS, position: at(600, 300) });
    await act(async () => {});
    expect(api.attachmentAddPaths).not.toHaveBeenCalled();
    emit({ type: "drop", paths: PATHS, position: at(300, 150) });
    await waitFor(() => expect(api.attachmentAddPaths).toHaveBeenCalledWith("s-1", PATHS));
    expect(api.attachmentAddPaths).toHaveBeenCalledTimes(1);
    view.unmount();
    vi.mocked(api.attachmentAddPaths).mockClear();
    dnd.handlers = [];
  }
});

test("drop_outside_does_nothing", async () => {
  const { container } = await mountOne();
  emit({ type: "enter", paths: PATHS, position: at(100, 100) });
  emit({ type: "over", position: at(100, 100) });
  expect(container.querySelector('[data-dropping="true"]')).toBeNull();
  emit({ type: "drop", paths: PATHS, position: at(100, 100) });
  await act(async () => {});
  expect(api.attachmentAddPaths).not.toHaveBeenCalled();
});

test("outline_while_files_are_over", async () => {
  const { container } = await mountOne();
  const dropping = () => container.querySelector('[data-dropping="true"]');
  expect(dropping()).toBeNull();

  emit({ type: "enter", paths: PATHS, position: at(600, 300) });
  emit({ type: "over", position: at(600, 300) });
  expect(dropping()).not.toBeNull();

  emit({ type: "leave" });
  expect(dropping()).toBeNull();

  emit({ type: "enter", paths: PATHS, position: at(600, 300) });
  emit({ type: "over", position: at(600, 300) });
  expect(dropping()).not.toBeNull();
  emit({ type: "drop", paths: PATHS, position: at(600, 300) });
  expect(dropping()).toBeNull();
  await act(async () => {});
});

test("only_the_box_under_the_drop_takes_it", async () => {
  const { container } = render(
    <>
      {composer("s-1", BOX_1)}
      {composer("s-2", BOX_2)}
    </>,
  );
  await waitFor(() => expect(dnd.handlers.length).toBe(2));
  const host = (key: string) => container.querySelector(`[data-session="${key}"]`) as HTMLElement;

  emit({ type: "enter", paths: PATHS, position: at(600, 700) });
  emit({ type: "over", position: at(600, 700) });
  expect(host("s-2").querySelector('[data-dropping="true"]')).not.toBeNull();
  expect(host("s-1").querySelector('[data-dropping="true"]')).toBeNull();

  emit({ type: "drop", paths: PATHS, position: at(600, 700) });
  await waitFor(() => expect(api.attachmentAddPaths).toHaveBeenCalledWith("s-2", PATHS));
  expect(api.attachmentAddPaths).toHaveBeenCalledTimes(1);
  expect(api.attachmentAddPaths).not.toHaveBeenCalledWith("s-1", expect.anything());
});

test("listener_is_removed_on_unmount", async () => {
  const view = await mountOne();
  const [off] = dnd.unlisten;
  expect(off).not.toHaveBeenCalled();
  view.unmount();
  await waitFor(() => expect(off).toHaveBeenCalledTimes(1));
});
