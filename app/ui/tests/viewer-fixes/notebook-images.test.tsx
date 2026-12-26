import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ViewerFile } from "../../src/api";
import NotebookView from "../../src/viewer/notebook/NotebookView";
import { notebookRead, viewerBytes, viewerOpenRelative } from "../../src/viewer/viewerApi";
import { FILE, notebook, props } from "../notebook-viewer/helpers";
import { resetList } from "../notebook-viewer/mocks";

vi.mock("../../src/viewer/viewerApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/viewerApi")>()),
  notebookRead: vi.fn(),
  viewerOpenRelative: vi.fn(),
  viewerBytes: vi.fn(),
}));
vi.mock("../../src/api", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/api")>()),
  viewerClose: vi.fn(async () => {}),
}));
vi.mock("../../src/viewer/tokens/CodeBlock", async () => ({
  CodeBlock: (await import("../notebook-viewer/mocks")).CodeBlockMock,
}));
vi.mock("react-virtuoso", async () => ({
  Virtuoso: (await import("../notebook-viewer/mocks")).FakeVirtuoso,
}));

const realCreate = URL.createObjectURL;
const realRevoke = URL.revokeObjectURL;

beforeEach(() => {
  resetList();
  URL.createObjectURL = vi.fn(() => "blob:fake-image");
  URL.revokeObjectURL = vi.fn();
  let n = 0;
  vi.mocked(viewerOpenRelative).mockImplementation(async (): Promise<ViewerFile> => {
    const id = `p-fake-${n++}`;
    return { ...FILE, id, path: `/fake/root/${id}.png`, kind: "image", mediaType: "image/png" };
  });
  vi.mocked(viewerBytes).mockImplementation(async () => new Uint8Array([1]).buffer);
});
afterEach(() => {
  cleanup();
  URL.createObjectURL = realCreate;
  URL.revokeObjectURL = realRevoke;
});

test("each notebook tab loads its own images", async () => {
  const source = Array.from({ length: 64 }, (_, i) => `![fake ${i}](img/f${i}.png)`).join("\n\n");
  vi.mocked(notebookRead).mockResolvedValue(
    notebook([{ kind: "markdown", source, attachments: {} }]),
  );
  const one = render(<NotebookView {...props()} />);
  await waitFor(() => expect(within(one.container).getAllByRole("img")).toHaveLength(64));
  const two = render(<NotebookView {...props()} file={{ ...FILE, id: "fake-notebook-2" }} />);
  await waitFor(() => expect(within(two.container).getAllByRole("img")).toHaveLength(64));
  expect(screen.queryByText("Too many images to load")).toBeNull();
});
