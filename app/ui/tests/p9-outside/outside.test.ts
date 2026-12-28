import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ViewerFile } from "../../src/api";

type Batch = { paths: string[]; foldersSkipped: number };

const fake = vi.hoisted(() => ({
  outsideFilesTake: vi.fn(),
  viewerOpenOutside: vi.fn(),
  onOutsideFiles: vi.fn(),
  listeners: [] as (() => void)[],
}));

vi.mock("../../src/api", () => ({
  outsideFilesTake: fake.outsideFilesTake,
  viewerOpenOutside: fake.viewerOpenOutside,
  onOutsideFiles: fake.onOutsideFiles,
}));

import { startOutsideOpen } from "../../src/workspace/outside";

const FOLDER_FROM_OUTSIDE = "Peroun opens files from outside; add a folder from New session";

const fakeFile = (path: string): ViewerFile => ({
  id: `fake-id-${path}`,
  path,
  name: path.slice(path.lastIndexOf("/") + 1),
  kind: "code",
  bytes: 12,
  modifiedMs: 1000,
  mediaType: null,
  language: "ts",
  tooLarge: false,
  repo: null,
  relative: null,
  quickLook: false,
});

const fakePaths = (n: number, prefix = "fake") =>
  Array.from({ length: n }, (_, i) => `/fake/outside/${prefix}-${String(i).padStart(2, "0")}.txt`);

let batches: Batch[] = [];
let stop: (() => void) | null = null;

function start() {
  const show = vi.fn<(file: ViewerFile) => void>();
  const notice = vi.fn<(text: string) => void>();
  stop = startOutsideOpen({ show, notice });
  return { show, notice };
}

const shownPaths = (show: { mock: { calls: unknown[][] } }) =>
  show.mock.calls.map((c) => (c[0] as ViewerFile).path);

beforeEach(() => {
  batches = [];
  fake.listeners = [];
  fake.outsideFilesTake.mockImplementation(
    async () => batches.shift() ?? { paths: [], foldersSkipped: 0 },
  );
  fake.viewerOpenOutside.mockImplementation(async (path: string) => fakeFile(path));
  fake.onOutsideFiles.mockImplementation((cb: () => void) => {
    fake.listeners.push(cb);
    return () => {
      fake.listeners = fake.listeners.filter((l) => l !== cb);
    };
  });
});

afterEach(() => {
  stop?.();
  stop = null;
  vi.clearAllMocks();
});

test("batches_open_twenty_and_name_the_rest", async () => {
  const first = fakePaths(21);
  batches.push({ paths: first, foldersSkipped: 0 });
  const { show, notice } = start();

  await vi.waitFor(() => expect(notice).toHaveBeenCalledTimes(1));
  await vi.waitFor(() => expect(show).toHaveBeenCalledTimes(20));
  expect(fake.outsideFilesTake).toHaveBeenCalledTimes(1);
  expect(fake.viewerOpenOutside.mock.calls.map((c) => c[0])).toEqual(first.slice(0, 20));
  expect(shownPaths(show)).toEqual(first.slice(0, 20));
  expect(notice.mock.calls[0][0]).toMatch(/^1 more file\b/);
  expect(notice.mock.calls[0][0]).not.toMatch(/^1 more files/);

  const second = fakePaths(25, "later");
  batches.push({ paths: second, foldersSkipped: 0 });
  expect(fake.listeners.length).toBeGreaterThan(0);
  for (const cb of fake.listeners) cb();

  await vi.waitFor(() => expect(notice).toHaveBeenCalledTimes(2));
  await vi.waitFor(() => expect(show).toHaveBeenCalledTimes(40));
  expect(fake.outsideFilesTake).toHaveBeenCalledTimes(2);
  expect(shownPaths(show).slice(20)).toEqual(second.slice(0, 20));
  expect(notice.mock.calls[1][0]).toBe("5 more files were not opened; open them again");
});

test("a_folder_argument_gives_the_notice", async () => {
  batches.push({ paths: [], foldersSkipped: 1 });
  const { show, notice } = start();

  await vi.waitFor(() => expect(notice).toHaveBeenCalledTimes(1));
  expect(notice).toHaveBeenCalledWith(FOLDER_FROM_OUTSIDE);
  await new Promise((r) => setTimeout(r, 20));
  expect(notice).toHaveBeenCalledTimes(1);
  expect(show).not.toHaveBeenCalled();
  expect(fake.viewerOpenOutside).not.toHaveBeenCalled();
});
