import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ViewerFile } from "../../src/api";
import { MarkdownBody } from "../../src/viewer/markdown/MarkdownBody";
import { ImageQueueContext, makeImageQueue } from "../../src/viewer/markdown/RelativeImage";
import { viewerBytes, viewerOpenRelative } from "../../src/viewer/viewerApi";
import { fakeFile } from "../markdown-html-viewer/helpers";

vi.mock("../../src/viewer/viewerApi", async (orig) =>
  (await import("../markdown-html-viewer/mocks")).viewerApiMock(orig),
);
vi.mock("../../src/api", async (orig) =>
  (await import("../markdown-html-viewer/mocks")).apiMock(orig),
);
vi.mock("../../src/viewer/tokens/CodeBlock", async () =>
  (await import("../markdown-html-viewer/mocks")).codeBlockMock(),
);

const base = fakeFile();
const realCreate = URL.createObjectURL;
const realRevoke = URL.revokeObjectURL;
const MIB = 1024 * 1024;

beforeEach(() => {
  vi.clearAllMocks();
  let n = 0;
  URL.createObjectURL = vi.fn(() => `blob:fake-image-${n++}`);
  URL.revokeObjectURL = vi.fn();
  vi.mocked(viewerBytes).mockImplementation(async () => new Uint8Array([1]).buffer);
});
afterEach(() => {
  cleanup();
  URL.createObjectURL = realCreate;
  URL.revokeObjectURL = realRevoke;
});

let next = 0;
const probeOf = (path: string, bytes: number): ViewerFile => ({
  ...fakeFile({ id: `p-fake-${next++}`, name: "big.png", path, bytes }),
  kind: "image",
  mediaType: "image/png",
});

const show = (text: string) =>
  render(
    <ImageQueueContext.Provider value={makeImageQueue()}>
      <MarkdownBody text={text} base={base} openFile={vi.fn()} />
    </ImageQueueContext.Provider>,
  );

test("refs to one file share a single fetch", async () => {
  vi.mocked(viewerOpenRelative).mockImplementation(async () => probeOf("/r/img/big.png", 60 * MIB));
  const refs = ["img/big.png", "./img/big.png", "img/../img/big.png"];
  const text = Array.from({ length: 30 }, (_, i) => `![fake ${i}](${refs[i % 3]})`).join("\n\n");
  show(text);
  await waitFor(() => expect(screen.getAllByRole("img")).toHaveLength(30));
  expect(viewerBytes).toHaveBeenCalledTimes(1);
  expect(URL.createObjectURL).toHaveBeenCalledTimes(1);
  cleanup();
  expect(URL.revokeObjectURL).toHaveBeenCalledTimes(1);
});

test("a document stops fetching images past 64 MiB and shows their alt text", async () => {
  vi.mocked(viewerOpenRelative).mockImplementation(async (_id, rel) =>
    probeOf(`/r/${rel}`, 20 * MIB),
  );
  const text = Array.from({ length: 6 }, (_, i) => `![fake ${i}](img/f${i}.png)`).join("\n\n");
  show(text);
  await waitFor(() => expect(screen.getAllByRole("img")).toHaveLength(3));
  await waitFor(() => expect(screen.getByText("fake 5")).toBeInTheDocument());
  expect(viewerBytes).toHaveBeenCalledTimes(3);
  expect(screen.getByText("fake 3")).toBeInTheDocument();
});
