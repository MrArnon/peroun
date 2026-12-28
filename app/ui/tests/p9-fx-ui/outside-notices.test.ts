import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ViewerFile } from "../../src/api";

const fake = vi.hoisted(() => ({
  outsideFilesTake: vi.fn(),
  viewerOpenOutside: vi.fn(),
  onOutsideFiles: vi.fn(() => () => {}),
}));

vi.mock("../../src/api", () => fake);

import { FOLDER_FROM_OUTSIDE, startOutsideOpen } from "../../src/workspace/outside";

const fakeFile = (path: string) => ({ id: `fake-id-${path}`, path }) as unknown as ViewerFile;
const paths = (n: number) => Array.from({ length: n }, (_, i) => `/fake/outside/f-${i}.txt`);

let stop: (() => void) | null = null;

beforeEach(() => {
  fake.viewerOpenOutside.mockImplementation(async (path: string) => {
    if (path.endsWith("f-0.txt")) throw "Fake refusal for the first file";
    return fakeFile(path);
  });
});

afterEach(() => {
  stop?.();
  stop = null;
  vi.clearAllMocks();
});

test("one_batch_gives_one_notice_with_every_line", async () => {
  fake.outsideFilesTake.mockResolvedValueOnce({ paths: paths(22), foldersSkipped: 1 });
  const show = vi.fn();
  const notice = vi.fn<(text: string) => void>();
  stop = startOutsideOpen({ show, notice });

  await vi.waitFor(() => expect(notice).toHaveBeenCalled());
  await new Promise((r) => setTimeout(r, 20));
  expect(notice).toHaveBeenCalledTimes(1);
  const text = notice.mock.calls[0][0];
  expect(text).toContain("Fake refusal for the first file");
  expect(text).toContain("2 more files were not opened; open them again");
  expect(text).toContain(FOLDER_FROM_OUTSIDE);
  expect(show).toHaveBeenCalledTimes(19);
});
