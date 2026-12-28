import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import PptxView from "../../src/viewer/office/PptxView";
import { slidesLayout } from "../../src/viewer/viewerApi";
import { viewProps } from "../office-viewer/helpers";
import {
  FAILED_LINE,
  findCard,
  layoutFixture,
  mount,
  outlineOf,
  pptxFile,
  resetCore,
  stubBlobUrls,
  stubLayout,
  toggle,
} from "./helpers";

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

let restoreLayout: () => void = () => {};
let urls: ReturnType<typeof stubBlobUrls>;

beforeEach(() => {
  localStorage.clear();
  resetCore();
  restoreLayout = stubLayout(960, 600);
  urls = stubBlobUrls();
});

afterEach(() => {
  cleanup();
  urls.restore();
  restoreLayout();
});

const outlineHeading = (n: number) =>
  screen.queryByRole("heading", { name: `Fake outline title ${n}` });

test("slides_are_the_default_when_the_layout_reads", async () => {
  mount(layoutFixture("rho-layout"));
  const first = await findCard(1);
  expect(await screen.findByText("Fake quarterly review")).toBeInTheDocument();
  expect(first.contains(screen.getByText("Fake quarterly review"))).toBe(true);
  expect(slidesLayout).toHaveBeenCalledWith("fake-pptx-1");

  const slides = toggle("Slides");
  const outline = toggle("Outline");
  expect(slides).toHaveAttribute("aria-pressed", "true");
  expect(outline).toHaveAttribute("aria-pressed", "false");
  expect(slides.compareDocumentPosition(outline) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  expect(outlineHeading(1)).toBeNull();
  expect(screen.queryByText(FAILED_LINE)).toBeNull();

  fireEvent.click(outline);
  expect(await screen.findByRole("heading", { name: "Fake outline title 1" })).toBeVisible();
  expect(toggle("Outline")).toHaveAttribute("aria-pressed", "true");
  expect(toggle("Slides")).toHaveAttribute("aria-pressed", "false");
  fireEvent.click(toggle("Slides"));
  await waitFor(() => expect(outlineHeading(1)).toBeNull());
});

test("outline_when_it_does_not", async () => {
  mount(new Error("fake layout failure"), outlineOf(layoutFixture("rho-layout")));
  expect(await screen.findByText(FAILED_LINE)).toBeVisible();
  expect(await screen.findByRole("heading", { name: "Fake outline title 1" })).toBeVisible();
  expect(slidesLayout).toHaveBeenCalledWith("fake-pptx-1");
  expect(screen.queryByText("Fake quarterly review")).toBeNull();
  expect(screen.queryByRole("button", { name: "Slides", pressed: true })).toBeNull();
});

test("switch_is_kept", async () => {
  const layout = layoutFixture("rho-layout");
  const first = mount(layout);
  await findCard(1);
  fireEvent.click(toggle("Outline"));
  expect(await screen.findByRole("heading", { name: "Fake outline title 1" })).toBeVisible();
  first.unmount();

  const second = render(<PptxView {...viewProps(pptxFile)} />);
  expect(await screen.findByRole("heading", { name: "Fake outline title 1" })).toBeVisible();
  await waitFor(() => expect(toggle("Outline")).toHaveAttribute("aria-pressed", "true"));
  expect(toggle("Slides")).toHaveAttribute("aria-pressed", "false");
  expect(outlineHeading(1)).not.toBeNull();

  fireEvent.click(toggle("Slides"));
  await waitFor(() => expect(outlineHeading(1)).toBeNull());
  second.unmount();

  mount(layout);
  await findCard(1);
  expect(await screen.findByText("Fake quarterly review")).toBeInTheDocument();
  expect(toggle("Slides")).toHaveAttribute("aria-pressed", "true");
});
