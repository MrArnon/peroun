import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { MEDIA_AT_ONCE, MEDIA_MAX } from "../../src/viewer/slides/limits";
import { mediaGate, mediaQueue } from "../../src/viewer/slides/usePicture";
import { slidesMedia } from "../../src/viewer/viewerApi";

vi.mock("../../src/viewer/viewerApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/viewerApi")>()),
  slidesMedia: vi.fn(),
}));

const BYTES = new Uint8Array([1, 2, 3]).buffer;
const settle = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

beforeEach(() => {
  vi.mocked(slidesMedia).mockReset().mockResolvedValue(BYTES);
});

afterEach(() => {
  vi.mocked(slidesMedia).mockReset();
});

function ask(request: ReturnType<typeof mediaQueue>, part: string) {
  return new Promise<ArrayBuffer | null>((resolve) => request(part, resolve));
}

test("revisiting_a_picture_does_not_use_up_the_deck_cap", async () => {
  const request = mediaQueue("fake-deck");
  for (let i = 0; i < MEDIA_MAX + 10; i++) {
    expect(await ask(request, "ppt/media/fake-logo.png")).toBe(BYTES);
  }
});

test("a_new_picture_past_the_deck_cap_is_refused", async () => {
  const request = mediaQueue("fake-deck");
  for (let i = 0; i < MEDIA_MAX; i++) {
    expect(await ask(request, `ppt/media/fake-${i}.png`)).toBe(BYTES);
  }
  expect(await ask(request, "ppt/media/fake-one-more.png")).toBeNull();
  expect(await ask(request, "ppt/media/fake-0.png")).toBe(BYTES);
  expect(slidesMedia).toHaveBeenCalledTimes(MEDIA_MAX + 1);
});

test("a_reloaded_deck_waits_for_the_old_calls", async () => {
  const pending: (() => void)[] = [];
  vi.mocked(slidesMedia).mockImplementation(
    () =>
      new Promise<ArrayBuffer>((resolve) => {
        pending.push(() => resolve(BYTES));
      }),
  );
  const gate = mediaGate();
  const before = mediaQueue("fake-deck", gate);
  const after = mediaQueue("fake-deck", gate);
  for (let i = 0; i < MEDIA_AT_ONCE; i++) before(`ppt/media/fake-old-${i}.png`, () => {});
  for (let i = 0; i < MEDIA_AT_ONCE; i++) after(`ppt/media/fake-new-${i}.png`, () => {});
  await settle();
  expect(slidesMedia).toHaveBeenCalledTimes(MEDIA_AT_ONCE);
  (pending.shift() as () => void)();
  await settle();
  expect(slidesMedia).toHaveBeenCalledTimes(MEDIA_AT_ONCE + 1);
});
