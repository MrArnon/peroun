import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import PptxView from "../../src/viewer/office/PptxView";
import { slidesLayout, slidesRead } from "../../src/viewer/viewerApi";
import { viewProps } from "../office-viewer/helpers";
import { layoutFixture, outlineOf, pptxFile, resetCore } from "../slides-viewer/helpers";

vi.mock("react-virtuoso", async () => (await import("../helpers/virtuoso")).mockVirtuoso());
vi.mock("../../src/viewer/viewerApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/viewerApi")>()),
  viewerBytes: vi.fn(),
  slidesRead: vi.fn(),
  slidesLayout: vi.fn(),
  slidesMedia: vi.fn(),
}));
vi.mock("../../src/api", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/api")>()),
  viewerOpenDefault: vi.fn(),
}));

beforeEach(() => {
  localStorage.clear();
  resetCore();
});

afterEach(cleanup);

test("slides_show_a_loading_status_while_the_layout_is_read", async () => {
  vi.mocked(slidesRead).mockResolvedValue(outlineOf(layoutFixture("rho-layout")));
  vi.mocked(slidesLayout).mockReturnValue(new Promise(() => {}));
  render(<PptxView {...viewProps(pptxFile)} />);
  expect(await screen.findByRole("status")).toHaveTextContent("Loading…");
});

test("the_outline_shows_no_loading_status", async () => {
  localStorage.setItem("peroun.viewer.slidesMode", "outline");
  vi.mocked(slidesRead).mockResolvedValue(outlineOf(layoutFixture("rho-layout")));
  vi.mocked(slidesLayout).mockReturnValue(new Promise(() => {}));
  render(<PptxView {...viewProps(pptxFile)} />);
  expect(await screen.findByRole("heading", { name: "Fake outline title 1" })).toBeInTheDocument();
  expect(screen.queryByRole("status")).not.toBeInTheDocument();
});
