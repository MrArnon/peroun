import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import ImageView from "../../src/viewer/image/ImageView";
import { fitScale, nextZoom, ZOOM_STEPS } from "../../src/viewer/image/zoom";
import * as viewerApi from "../../src/viewer/viewerApi";
import {
  type BlobUrls,
  fakeBytes,
  fakeFile,
  stubBlobUrls,
  stubLayout,
  stubObservers,
  viewProps,
} from "./helpers";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");

let urls: BlobUrls;
let restoreLayout: () => void;

beforeEach(() => {
  vi.spyOn(navigator, "platform", "get").mockReturnValue("MacIntel");
  vi.mocked(viewerApi.viewerBytes).mockReset().mockResolvedValue(fakeBytes());
  vi.mocked(api.viewerOpenDefault).mockReset().mockResolvedValue(undefined);
  urls = stubBlobUrls();
  restoreLayout = stubLayout();
  stubObservers();
});

afterEach(() => {
  cleanup();
  urls.restore();
  restoreLayout();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const image = (src?: string) =>
  waitFor(() => {
    const img = screen.getByRole("img", { name: /alpha\.png|nu-fake\.svg/ }) as HTMLImageElement;
    if (src) expect(img.getAttribute("src")).toBe(src);
    return img;
  });

function load(img: HTMLImageElement, w = 1600, h = 900) {
  Object.defineProperty(img, "naturalWidth", { configurable: true, value: w });
  Object.defineProperty(img, "naturalHeight", { configurable: true, value: h });
  fireEvent.load(img);
}

// Percentages shown as text, not the "100%" button.
const shownZoom = () =>
  screen
    .queryAllByText(/^\s*\d+(\.\d+)?\s?%\s*$/)
    .filter((el) => !el.closest("button"))
    .map((el) => (el.textContent ?? "").replace(/\s/g, ""));

const expectZoom = (pct: string) => waitFor(() => expect(shownZoom()).toContain(pct));
const button = (name: RegExp) => screen.getByRole("button", { name });

async function shown(file = fakeFile()) {
  const view = render(<ImageView {...viewProps(file)} />);
  const img = await image();
  load(img);
  return { ...view, img, file };
}

test("image_shows_through_a_blob_url", async () => {
  render(<ImageView {...viewProps(fakeFile({ id: "vf-fake-image" }))} />);
  const img = await image("blob:fake-origin/fake-1");
  expect(viewerApi.viewerBytes).toHaveBeenCalledWith("vf-fake-image");
  expect(urls.blobs).toHaveLength(1);
  expect(urls.blobs[0]).toBeInstanceOf(Blob);
  expect(urls.blobs[0].type).toBe("image/png");
  expect(urls.blobs[0].size).toBe(8);
  expect(img.tagName).toBe("IMG");
  expect(img).toHaveAttribute("alt", "alpha.png");
  expect(img).toHaveAttribute("decoding", "async");
});

test("fit_and_actual_size", async () => {
  expect(fitScale({ w: 1600, h: 900 }, { w: 800, h: 800 })).toBeCloseTo(0.5);
  expect(fitScale({ w: 400, h: 1000 }, { w: 800, h: 500 })).toBeCloseTo(0.5);
  expect(fitScale({ w: 100, h: 50 }, { w: 800, h: 800 })).toBe(1);
  expect(fitScale({ w: 800, h: 800 }, { w: 800, h: 800 })).toBe(1);

  await shown();
  await waitFor(() => expect(shownZoom().length).toBeGreaterThan(0));
  const fitted = Number.parseFloat(shownZoom()[0]);
  expect(fitted).toBeLessThanOrEqual(50);
  expect(fitted).toBeGreaterThan(0);
  fireEvent.click(button(/^100\s?%$/));
  await expectZoom("100%");
  fireEvent.click(button(/^fit$/i));
  await waitFor(() => expect(shownZoom()).toContain(`${fitted}%`));
});

test("zoom_keys_and_wheel", async () => {
  expect([...ZOOM_STEPS]).toEqual([0.1, 0.25, 0.5, 0.75, 1, 1.5, 2, 3, 4, 8]);
  expect(nextZoom(1, 1)).toBe(1.5);
  expect(nextZoom(1, -1)).toBe(0.75);
  expect(nextZoom(0.6, 1)).toBe(0.75);
  expect(nextZoom(0.6, -1)).toBe(0.5);
  expect(nextZoom(8, 1)).toBe(8);
  expect(nextZoom(0.1, -1)).toBe(0.1);

  const { img } = await shown();
  fireEvent.click(button(/^100\s?%$/));
  await expectZoom("100%");
  fireEvent.keyDown(img, { key: "=", code: "Equal", metaKey: true });
  await expectZoom("150%");
  fireEvent.wheel(img, { deltaY: -100, metaKey: true, clientX: 200, clientY: 150 });
  await expectZoom("200%");
  fireEvent.keyDown(img, { key: "-", code: "Minus", metaKey: true });
  await expectZoom("150%");
  fireEvent.wheel(img, { deltaY: 100, metaKey: true, clientX: 200, clientY: 150 });
  await expectZoom("100%");

  const notPrevented = fireEvent.wheel(img, { deltaY: -100, clientX: 200, clientY: 150 });
  expect(notPrevented).toBe(true);
  await act(async () => {});
  expect(shownZoom()).toContain("100%");
  expect(shownZoom()).not.toContain("150%");
});

test("dimensions_in_the_toolbar", async () => {
  await shown();
  expect(await screen.findByText(/^\s*1600 × 900 px\s*$/)).toBeInTheDocument();
  await waitFor(() => expect(shownZoom().length).toBeGreaterThan(0));
  fireEvent.click(button(/^100\s?%$/));
  await expectZoom("100%");
  fireEvent.click(button(/^zoom in$/i));
  await expectZoom("150%");
  fireEvent.click(button(/^zoom out$/i));
  await expectZoom("100%");
});

test("undecodable_image_says_so", async () => {
  render(<ImageView {...viewProps(fakeFile({ id: "vf-fake-odd" }))} />);
  fireEvent.error(await image());
  expect(await screen.findByText("This image type cannot be shown here")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Open in default app" }));
  await waitFor(() => expect(api.viewerOpenDefault).toHaveBeenCalledWith("vf-fake-odd"));
});

test("svg_only_as_an_image", async () => {
  const markup =
    '<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40">' +
    '<script>window.fakeSvgRan = true</script><rect id="fake-svg-rect" width="80" height="40"/>' +
    "</svg>";
  vi.mocked(viewerApi.viewerBytes).mockResolvedValue(new TextEncoder().encode(markup).buffer);
  const file = fakeFile({ name: "nu-fake.svg", path: "/fake/root/nu-fake.svg" });
  render(<ImageView {...viewProps({ ...file, mediaType: "image/svg+xml" })} />);
  load(await image(), 80, 40);
  await act(async () => {});
  expect(urls.blobs[0].type).toBe("image/svg+xml");
  expect(document.querySelectorAll("img")).toHaveLength(1);
  // Toolbar icons are 16 × 16 inline drawings; any other drawing would be the file's markup.
  const drawings = [...document.querySelectorAll("svg")].filter(
    (el) => el.getAttribute("viewBox") !== "0 0 16 16",
  );
  expect(drawings).toHaveLength(0);
  expect(document.getElementById("fake-svg-rect")).toBeNull();
  expect(document.querySelectorAll("script, rect")).toHaveLength(0);
  expect((window as unknown as { fakeSvgRan?: boolean }).fakeSvgRan).toBeUndefined();
});

test("blob_urls_are_revoked", async () => {
  const file = fakeFile();
  const view = render(<ImageView {...viewProps(file, 0)} />);
  await image("blob:fake-origin/fake-1");
  expect(urls.revoke).not.toHaveBeenCalled();
  view.rerender(<ImageView {...viewProps(file, 1)} />);
  await image("blob:fake-origin/fake-2");
  expect(viewerApi.viewerBytes).toHaveBeenCalledTimes(2);
  await waitFor(() => expect(urls.revoke).toHaveBeenCalledWith("blob:fake-origin/fake-1"));
  expect(urls.revoke).not.toHaveBeenCalledWith("blob:fake-origin/fake-2");
  view.unmount();
  expect(urls.revoke).toHaveBeenCalledWith("blob:fake-origin/fake-2");
});

const scrolledAncestor = (img: Element) => {
  for (let el = img.parentElement; el && el !== document.body; el = el.parentElement)
    if (el.scrollLeft === 300 && el.scrollTop === 120) return el;
  return null;
};

test("image_reload_keeps_zoom_and_scroll", async () => {
  const file = fakeFile();
  const view = render(<ImageView {...viewProps(file, 0)} />);
  const first = await image("blob:fake-origin/fake-1");
  load(first);
  fireEvent.click(button(/^100\s?%$/));
  fireEvent.click(button(/^zoom in$/i));
  fireEvent.click(button(/^zoom in$/i));
  await expectZoom("200%");
  for (let el = first.parentElement; el && el !== document.body; el = el.parentElement) {
    el.scrollLeft = 300;
    el.scrollTop = 120;
    fireEvent.scroll(el);
  }

  view.rerender(<ImageView {...viewProps(file, 1)} />);
  const second = await image("blob:fake-origin/fake-2");
  load(second);
  await act(async () => {});
  await expectZoom("200%");
  expect(shownZoom()).not.toContain("50%");
  await waitFor(() => expect(scrolledAncestor(second)).not.toBeNull());
});
