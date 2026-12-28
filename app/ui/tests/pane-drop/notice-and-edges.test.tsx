import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

type DragEvent = {
  payload: { type: string; position: { x: number; y: number }; paths?: string[] };
};

const hoisted = vi.hoisted(() => ({
  listeners: [] as ((e: DragEvent) => void)[],
  viewerOpenDropped: vi.fn(),
}));

vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({
    onDragDropEvent: async (cb: (e: DragEvent) => void) => {
      hoisted.listeners.push(cb);
      return () => {};
    },
  }),
}));
vi.mock("../../src/api", () => ({ viewerOpenDropped: hoisted.viewerOpenDropped }));

const { PaneDropTarget } = await import("../../src/workspace/drop/PaneDrop");

const fakeFile = { id: "fake-id", path: "/fake/a.txt", name: "a.txt" };

function box(el: Element, left: number, right: number) {
  vi.spyOn(el, "getBoundingClientRect").mockReturnValue({
    left,
    right,
    top: 0,
    bottom: 100,
    x: left,
    y: 0,
    width: right - left,
    height: 100,
    toJSON: () => ({}),
  } as DOMRect);
}

function panes(onOpen: (files: unknown[], paneId: string) => void) {
  render(
    <>
      <section data-testid="left">
        <PaneDropTarget paneId="left" onOpen={onOpen} />
      </section>
      <section data-testid="right">
        <PaneDropTarget paneId="right" onOpen={onOpen} />
      </section>
    </>,
  );
  box(screen.getByTestId("left"), 0, 100);
  box(screen.getByTestId("right"), 100, 200);
}

const drop = (x: number) =>
  act(async () => {
    for (const cb of hoisted.listeners)
      cb({ payload: { type: "drop", position: { x, y: 50 }, paths: ["/fake/a.txt"] } });
  });

beforeEach(() => {
  hoisted.listeners.length = 0;
  hoisted.viewerOpenDropped.mockReset();
  Object.defineProperty(window, "devicePixelRatio", { configurable: true, value: 1 });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("a drop on the edge two panes share opens in one of them", async () => {
  hoisted.viewerOpenDropped.mockResolvedValue({
    opened: [fakeFile],
    folders: 0,
    refused: 0,
    more: 0,
  });
  const onOpen = vi.fn();
  panes(onOpen);
  await waitFor(() => expect(hoisted.listeners).toHaveLength(2));
  await drop(100);
  await waitFor(() => expect(onOpen).toHaveBeenCalledTimes(1));
  expect(hoisted.viewerOpenDropped).toHaveBeenCalledTimes(1);
  expect(onOpen).toHaveBeenCalledWith([fakeFile], "right");
});

test("the notice region is there before the notice, and says what could not be read", async () => {
  hoisted.viewerOpenDropped.mockResolvedValue({
    opened: [fakeFile],
    folders: 0,
    refused: 1,
    more: 0,
  });
  panes(vi.fn());
  await waitFor(() => expect(hoisted.listeners).toHaveLength(2));
  const [left] = screen.getAllByRole("status");
  expect(left).toBeEmptyDOMElement();
  await drop(50);
  await waitFor(() => expect(left).toHaveTextContent("The file could not be read"));
});
