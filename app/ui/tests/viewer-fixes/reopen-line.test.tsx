import { cleanup, render, screen, waitFor } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeAll, beforeEach, expect, test, vi } from "vitest";
import { tokenize } from "../../src/viewer/tokens/tokenize";
import type { KindViewProps } from "../../src/viewer/types";
import { gitFileDiffFull, viewerStat, viewerText } from "../../src/viewer/viewerApi";
import { content, numbered, plainTokens, props } from "../code-viewer/fixtures";
import { mockVirtuoso } from "../helpers/virtuoso";

vi.mock("../../src/viewer/viewerApi", () => ({
  viewerOpenRelative: vi.fn(),
  viewerText: vi.fn(),
  viewerBytes: vi.fn(),
  viewerStat: vi.fn(),
  viewerReveal: vi.fn(),
  viewerQuickLook: vi.fn(),
  gitFileDiffFull: vi.fn(),
}));
vi.mock("../../src/viewer/tokens/tokenize", () => ({ tokenize: vi.fn() }));

const virtuoso = mockVirtuoso();
let CodeView: ComponentType<KindViewProps>;

beforeAll(async () => {
  CodeView = (await import("../../src/viewer/code/CodeView")).default;
});

beforeEach(() => {
  localStorage.clear();
  vi.mocked(viewerText)
    .mockReset()
    .mockResolvedValue(content(numbered(100)));
  vi.mocked(viewerStat).mockReset().mockResolvedValue(null);
  vi.mocked(gitFileDiffFull)
    .mockReset()
    .mockReturnValue(new Promise(() => {}));
  vi.mocked(tokenize).mockImplementation((text: string) => Promise.resolve(plainTokens(text)));
});

afterEach(cleanup);

const center = (index: number) => expect.objectContaining({ index, align: "center" });

test("a new open of the same line scrolls to it again", async () => {
  const { rerender } = render(<CodeView {...props({ line: 12 })} />);
  await screen.findByText("line 1");
  await waitFor(() => expect(virtuoso.scrolls()).toContainEqual(center(11)));
  const before = virtuoso.scrolls().length;
  rerender(<CodeView {...props({ line: 12, opened: 1 })} />);
  await waitFor(() => expect(virtuoso.scrolls().slice(before)).toContainEqual(center(11)));
});
