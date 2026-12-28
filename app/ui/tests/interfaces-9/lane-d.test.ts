import { cleanup, fireEvent, render } from "@testing-library/react";
import { createElement, useRef } from "react";
import { afterEach, expect, test, vi } from "vitest";
import { useTreeDrop } from "../../src/chat/treeDrop";
import PaneDividers from "../../src/workspace/panes/PaneDividers";
import { paneColumns } from "../../src/workspace/panes/paneColumns";

afterEach(cleanup);

test("pane_columns_stub_gives_equal_columns", () => {
  const seen = new Set<string>();
  for (let count = 1; count <= 4; count++) {
    const equal = paneColumns(Array(count).fill(1));
    expect(equal, `${count} panes`).toMatch(/fr/);
    expect(paneColumns(Array.from({ length: count }, (_, i) => i + 1)), "weights are ignored").toBe(
      equal,
    );
    seen.add(equal);
  }
  expect(seen.size, "each pane count has its own columns").toBe(4);
});

test("pane_dividers_stub_renders_nothing", () => {
  const onResize = vi.fn();
  const root = { current: document.createElement("div") };
  const { container } = render(createElement(PaneDividers, { sizes: [1, 1], onResize, root }));
  expect(container).toBeEmptyDOMElement();
  expect(onResize).not.toHaveBeenCalled();
});

function Box(p: { onAttach: (paths: string[]) => void; onInsert: (text: string) => void }) {
  const box = useRef<HTMLDivElement | null>(null);
  useTreeDrop(box, { sessionKey: "k-fake-1", cwd: "/fake/work", ...p });
  return createElement("div", { ref: box, "data-testid": "fake-box" });
}

test("tree_drop_stub_does_nothing", () => {
  const onAttach = vi.fn();
  const onInsert = vi.fn();
  const { getByTestId } = render(createElement(Box, { onAttach, onInsert }));
  const box = getByTestId("fake-box");
  fireEvent.pointerEnter(box);
  fireEvent.pointerMove(box, { clientX: 10, clientY: 10 });
  fireEvent.pointerUp(box, { clientX: 10, clientY: 10 });
  fireEvent.drop(box);
  expect(onAttach).not.toHaveBeenCalled();
  expect(onInsert).not.toHaveBeenCalled();
});
