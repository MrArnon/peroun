import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import SlideView from "../../src/viewer/slides/SlideView";
import { pptxFile } from "../office-viewer/helpers";
import { layoutDeck, layoutSlide } from "./deck";
import { px } from "./helpers";

vi.mock("react-virtuoso", async () => (await import("../helpers/virtuoso")).mockVirtuoso());
vi.mock("../../src/viewer/viewerApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/viewerApi")>()),
  slidesMedia: vi.fn(),
}));

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

test("a_hidden_tab_keeps_the_slide_size", () => {
  let report: ResizeObserverCallback = () => {};
  class FakeResizeObserver {
    constructor(callback: ResizeObserverCallback) {
      report = callback;
    }
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  vi.stubGlobal("ResizeObserver", FakeResizeObserver);
  const resize = (width: number, height: number) =>
    act(() =>
      report(
        [{ contentRect: { width, height } } as unknown as ResizeObserverEntry],
        {} as ResizeObserver,
      ),
    );
  render(<SlideView file={pptxFile} deck={layoutDeck([layoutSlide(1)])} visible />);
  const width = () => {
    const card = screen.getByRole("article", { name: "Slide 1" });
    const sized = [...card.querySelectorAll<HTMLElement>("*")].find((el) => el.style.width);
    return px(sized?.style.width ?? "");
  };
  resize(960, 600);
  expect(width()).toBeCloseTo(960, 3);
  resize(0, 0);
  expect(width()).toBeCloseTo(960, 3);
});
