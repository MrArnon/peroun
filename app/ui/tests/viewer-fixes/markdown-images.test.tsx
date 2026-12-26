import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ViewerFile } from "../../src/api";
import { viewerClose } from "../../src/api";
import { MarkdownBody } from "../../src/viewer/markdown/MarkdownBody";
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

beforeEach(() => {
  vi.clearAllMocks();
  URL.createObjectURL = vi.fn(() => "blob:fake-image");
  URL.revokeObjectURL = vi.fn();
});
afterEach(() => {
  cleanup();
  URL.createObjectURL = realCreate;
  URL.revokeObjectURL = realRevoke;
});

test("a document with many image refs loads four at a time and stops at 64", async () => {
  const pending: (() => void)[] = [];
  let open = 0;
  let most = 0;
  let next = 0;
  vi.mocked(viewerOpenRelative).mockImplementation(async (): Promise<ViewerFile> => {
    open++;
    most = Math.max(most, open);
    await new Promise<void>((resolve) => pending.push(resolve));
    const id = `p-fake-${next++}`;
    const path = `/r/img/big-${id}.png`;
    return { ...fakeFile({ id, name: "big.png", path }), kind: "image", mediaType: "image/png" };
  });
  vi.mocked(viewerBytes).mockImplementation(async () => {
    open--;
    return new Uint8Array([1]).buffer;
  });
  const text = Array.from({ length: 70 }, (_, i) => `![fake ${i}](img/big.png)`).join("\n\n");
  render(<MarkdownBody text={text} base={base} openFile={vi.fn()} />);

  await waitFor(() => expect(pending.length).toBe(4));
  expect(screen.getAllByText("Too many images to load")).toHaveLength(6);
  for (let round = 0; round < 40 && pending.length > 0; round++) {
    await act(async () => {
      for (const resolve of pending.splice(0)) resolve();
    });
    await act(async () => {});
  }
  await waitFor(() => expect(screen.getAllByRole("img")).toHaveLength(64));
  expect(most).toBeLessThanOrEqual(4);
  expect(viewerOpenRelative).toHaveBeenCalledTimes(64);
  for (let i = 0; i < 64; i++) expect(viewerClose).toHaveBeenCalledWith(`p-fake-${i}`);
});
