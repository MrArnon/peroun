import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeAll, beforeEach, expect, test, vi } from "vitest";
import { tokenize } from "../../src/viewer/tokens/tokenize";
import type { KindViewProps } from "../../src/viewer/types";
import { viewerText } from "../../src/viewer/viewerApi";
import { mockVirtuoso } from "../helpers/virtuoso";
import {
  content,
  deferredTokenize,
  gutterNumbers,
  type Pending,
  plainTokens,
  props,
} from "./fixtures";

vi.mock("../../src/viewer/viewerApi", () => ({
  viewerOpenRelative: vi.fn(),
  viewerText: vi.fn(),
  viewerBytes: vi.fn(),
  viewerStat: vi.fn(),
  viewerReveal: vi.fn(),
  viewerQuickLook: vi.fn(),
  gitFileDiffFull: vi.fn(),
  tableOpen: vi.fn(),
  tableStatus: vi.fn(),
  tableSelectSheet: vi.fn(),
  tableRows: vi.fn(),
  tableSort: vi.fn(),
  tableSetHeader: vi.fn(),
  tableFind: vi.fn(),
  tableClose: vi.fn(),
  notebookRead: vi.fn(),
  slidesRead: vi.fn(),
}));

vi.mock("../../src/viewer/tokens/tokenize", () => ({ tokenize: vi.fn() }));

mockVirtuoso();

let CodeView: ComponentType<KindViewProps>;

beforeAll(async () => {
  CodeView = (await import("../../src/viewer/code/CodeView")).default;
});

beforeEach(() => {
  localStorage.clear();
  vi.mocked(viewerText).mockReset();
  vi.mocked(tokenize).mockReset();
  vi.mocked(tokenize).mockImplementation((text: string) => Promise.resolve(plainTokens(text)));
});

afterEach(cleanup);

const showText = (text: string, over: Parameters<typeof content>[1] = {}) =>
  vi.mocked(viewerText).mockResolvedValue(content(text, over));

test("lines_and_numbers", async () => {
  showText("a\nb\nc\n");
  const { container } = render(<CodeView {...props()} />);
  await screen.findByText("c");
  expect(screen.getByText("a")).toBeInTheDocument();
  expect(screen.getByText("b")).toBeInTheDocument();
  expect(gutterNumbers(container)).toEqual(["1", "2", "3"]);
  expect(viewerText).toHaveBeenCalledWith("fake-view-1");
});

test("tokens_render_as_spans_with_classes", async () => {
  showText("let x");
  vi.mocked(tokenize).mockResolvedValue([
    [
      { text: "let", type: "keyword" },
      { text: " x", type: null },
    ],
  ]);
  const { container } = render(<CodeView {...props()} />);
  await waitFor(() => expect(container.querySelector("span.tok.tok-keyword")).not.toBeNull());
  expect(container.querySelector("span.tok.tok-keyword")?.textContent).toBe("let");
  expect(container.textContent).toContain("let x");
});

test("plain_until_tokens_arrive", async () => {
  const calls: Pending[] = [];
  vi.mocked(tokenize).mockImplementation(deferredTokenize(calls));
  const answer = (text: string) => {
    const call = calls.find((c) => c.text === text);
    if (!call) throw new Error(`no tokenize call for ${text}`);
    return call;
  };

  vi.mocked(viewerText).mockResolvedValueOnce(content("let x"));
  const { container, rerender } = render(<CodeView {...props()} />);
  await screen.findByText("let x");
  await waitFor(() => expect(calls.some((c) => c.text === "let x")).toBe(true));
  expect(container.querySelector(".tok-keyword")).toBeNull();

  await act(async () => {
    answer("let x").resolve([
      [
        { text: "let", type: "keyword" },
        { text: " x", type: null },
      ],
    ]);
  });
  await waitFor(() => expect(container.querySelector(".tok-keyword")?.textContent).toBe("let"));

  vi.mocked(viewerText).mockResolvedValueOnce(content("let y"));
  rerender(<CodeView {...props({ reloadKey: 1 })} />);
  await waitFor(() => expect(calls.some((c) => c.text === "let y")).toBe(true));
  vi.mocked(viewerText).mockResolvedValueOnce(content("let z"));
  rerender(<CodeView {...props({ reloadKey: 2 })} />);
  await waitFor(() => expect(calls.some((c) => c.text === "let z")).toBe(true));

  await act(async () => {
    answer("let z").resolve([
      [
        { text: "let", type: "keyword" },
        { text: " z", type: null },
      ],
    ]);
  });
  await waitFor(() => expect(container.textContent).toContain("let z"));
  await act(async () => {
    answer("let y").resolve([[{ text: "let y", type: "string" }]]);
  });
  expect(container.querySelector(".tok-string")).toBeNull();
  expect(container.textContent).not.toContain("let y");
  expect(container.textContent).toContain("let z");
});

test("large_files_stay_plain", async () => {
  showText("x\n".repeat(50_001));
  render(<CodeView {...props()} />);
  await screen.findByText("Highlighting is off for large files");
  expect(tokenize).not.toHaveBeenCalled();
});

test("long_lines_stay_plain", async () => {
  const long = "y".repeat(10_001);
  showText(`let x\n${long}`);
  vi.mocked(tokenize).mockResolvedValue([
    [
      { text: "let", type: "keyword" },
      { text: " x", type: null },
    ],
    [{ text: long, type: "string" }],
  ]);
  const { container } = render(<CodeView {...props()} />);
  await waitFor(() => expect(container.querySelector(".tok-keyword")).not.toBeNull());
  expect(container.querySelector(".tok-string")).toBeNull();
  expect(container.textContent).toContain(long);
});

test("bidi_marks_are_visible", async () => {
  showText("a\u202Eb\u200Bc\nplain");
  vi.mocked(tokenize).mockImplementation(() => new Promise(() => {}));
  const plain = render(<CodeView {...props()} />).container;
  await waitFor(() => expect(plain.textContent).toContain("a<U+202E>b<U+200B>c"));
  expect(plain.textContent).not.toContain("\u202E");
  expect(plain.textContent).not.toContain("\u200B");
  cleanup();

  vi.mocked(tokenize).mockResolvedValue([
    [
      { text: "a\u202E", type: "keyword" },
      { text: "b\u200Bc", type: null },
    ],
    [{ text: "plain", type: null }],
  ]);
  const { container } = render(<CodeView {...props()} />);
  await waitFor(() => expect(container.querySelector(".tok-keyword")).not.toBeNull());
  expect(container.querySelector(".tok-keyword")?.textContent).toBe("a<U+202E>");
  expect(container.textContent).toContain("a<U+202E>b<U+200B>c");
  expect(container.textContent).not.toContain("\u202E");
  expect(container.textContent).not.toContain("\u200B");
});

test("markup_is_text", async () => {
  const ansi = "\u001b[31mred\u001b[0m";
  showText(`<script>alert(1)</script>\n${ansi}`);
  vi.mocked(tokenize).mockResolvedValue([
    [
      { text: "<script>", type: "tag" },
      { text: "alert(1)", type: null },
      { text: "</script>", type: "tag" },
    ],
    [{ text: ansi, type: null }],
  ]);
  const { container } = render(<CodeView {...props()} />);
  await waitFor(() => expect(container.querySelector(".tok-tag")).not.toBeNull());
  expect(document.querySelector("script")).toBeNull();
  expect(container.textContent).toContain("<script>alert(1)</script>");
  expect(container.textContent).toContain("[31mred");
});

test("crlf_and_lossy_notes", async () => {
  showText("a\nb\n", { crlf: true });
  render(<CodeView {...props()} />);
  expect(await screen.findByText(/CRLF line ends/)).toBeInTheDocument();
  expect(screen.queryByText(/Some characters could not be read/)).toBeNull();
  cleanup();

  showText("a\nb\n", { encoding: "lossy" });
  render(<CodeView {...props()} />);
  expect(await screen.findByText(/Some characters could not be read/)).toBeInTheDocument();
  expect(screen.queryByText(/CRLF line ends/)).toBeNull();
  cleanup();

  showText("a\nb\n");
  render(<CodeView {...props()} />);
  await screen.findByText("b");
  expect(screen.queryByText(/CRLF line ends/)).toBeNull();
  expect(screen.queryByText(/Some characters could not be read/)).toBeNull();
});
