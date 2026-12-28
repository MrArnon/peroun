import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import SlideView from "../../src/viewer/slides/SlideView";
import { pptxFile } from "../office-viewer/helpers";
import { layoutDeck, layoutSlide } from "./deck";

vi.mock("../../src/viewer/viewerApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/viewerApi")>()),
  slidesMedia: vi.fn(),
}));

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

test("the_slide_list_is_named_and_takes_focus", () => {
  render(<SlideView file={pptxFile} deck={layoutDeck([layoutSlide(1)])} visible />);
  const list = screen.getByLabelText(pptxFile.name);
  expect(list.getAttribute("data-virtuoso-scroller")).not.toBeNull();
  expect(list.tabIndex).toBe(0);
});
