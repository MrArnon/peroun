import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { MEDIA_AT_ONCE } from "../../src/viewer/slides/limits";
import { slidesMedia } from "../../src/viewer/viewerApi";
import { layoutDeck, layoutSlide, picture } from "./deck";
import { EMPTY_MEDIA, findCard, mount, resetCore, stubBlobUrls, stubLayout } from "./helpers";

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

type Pending = { part: string; resolve: (b: ArrayBuffer) => void; reject: (e: Error) => void };

const flush = () => act(() => new Promise<void>((resolve) => setTimeout(resolve, 20)));

test("pictures_load_lazily_four_at_a_time", async () => {
  const pending: Pending[] = [];
  let settled = 0;
  let peak = 0;
  vi.mocked(slidesMedia).mockImplementation(
    (_id, part) =>
      new Promise<ArrayBuffer>((resolve, reject) => {
        const done = () => {
          settled += 1;
        };
        pending.push({
          part,
          resolve: (b) => {
            done();
            resolve(b);
          },
          reject: (e) => {
            done();
            reject(e);
          },
        });
        peak = Math.max(peak, pending.length - settled);
      }),
  );
  const parts = Array.from({ length: 10 }, (_, i) => `ppt/media/fake-image-${i + 1}.png`);
  const view = mount(
    layoutDeck([
      layoutSlide(1, {
        shapes: parts.map((part, i) =>
          picture(part, { x: (i % 5) * 1_828_800, y: Math.floor(i / 5) * 1_828_800 }),
        ),
      }),
    ]),
  );
  const first = await findCard(1);

  await waitFor(() => expect(slidesMedia).toHaveBeenCalledTimes(MEDIA_AT_ONCE));
  await flush();
  expect(slidesMedia).toHaveBeenCalledTimes(MEDIA_AT_ONCE);
  for (const [id, part] of vi.mocked(slidesMedia).mock.calls) {
    expect(id).toBe("fake-pptx-1");
    expect(parts).toContain(part);
  }

  await act(async () => pending[0].reject(new Error("fake media failure")));
  expect(await within(first).findByText("Picture not shown")).toBeInTheDocument();
  await waitFor(() => expect(slidesMedia).toHaveBeenCalledTimes(MEDIA_AT_ONCE + 1));
  await flush();
  expect(slidesMedia).toHaveBeenCalledTimes(MEDIA_AT_ONCE + 1);

  for (let next = 1; next < parts.length; next++) {
    await waitFor(() => expect(pending.length).toBeGreaterThan(next));
    await act(async () => pending[next].resolve(EMPTY_MEDIA));
  }
  await flush();
  expect(peak).toBe(MEDIA_AT_ONCE);
  expect(
    vi
      .mocked(slidesMedia)
      .mock.calls.map(([, part]) => part)
      .sort(),
  ).toEqual([...parts].sort());

  await waitFor(() => {
    const shown = [...first.querySelectorAll("img")].map((img) => img.getAttribute("src"));
    expect(shown.filter((src) => src?.startsWith("blob:fake-slide-"))).toHaveLength(9);
  });
  expect(urls.created).toHaveLength(9);
  expect(screen.getAllByText("Picture not shown")).toHaveLength(1);
  expect(urls.revoke).not.toHaveBeenCalled();

  view.unmount();
  for (const url of urls.created) expect(urls.revoke).toHaveBeenCalledWith(url);
});
