import { cleanup, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { NotebookOutput } from "../../src/api";
import { notebookRead } from "../../src/viewer/viewerApi";
import { code, mount, notebook } from "../notebook-viewer/helpers";
import { resetList } from "../notebook-viewer/mocks";

vi.mock("../../src/viewer/viewerApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/viewerApi")>()),
  notebookRead: vi.fn(),
}));
vi.mock("../../src/viewer/tokens/CodeBlock", async () => ({
  CodeBlock: (await import("../notebook-viewer/mocks")).CodeBlockMock,
}));
vi.mock("react-virtuoso", async () => ({
  Virtuoso: (await import("../notebook-viewer/mocks")).FakeVirtuoso,
}));

beforeEach(() => {
  resetList();
  vi.mocked(notebookRead).mockReset();
});
afterEach(cleanup);

test("a cell with many HTML outputs mounts at most 20 frames", async () => {
  const outputs: NotebookOutput[] = Array.from({ length: 200 }, (_, i) => ({
    kind: "html",
    html: `<b>fake ${i}</b>`,
  }));
  outputs.push({ kind: "text", stream: "stdout", text: "fake tail" });
  const { articles } = await mount(notebook([code(outputs)]));
  expect(within(articles[0]).getAllByTitle("HTML output")).toHaveLength(20);
  expect(within(articles[0]).getAllByText("Output omitted")).toHaveLength(180);
  expect(within(articles[0]).getByText("fake tail")).toBeInTheDocument();
});
