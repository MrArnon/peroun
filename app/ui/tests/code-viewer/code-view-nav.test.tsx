import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeAll, beforeEach, expect, test, vi } from "vitest";
import { tokenize } from "../../src/viewer/tokens/tokenize";
import type { KindViewProps } from "../../src/viewer/types";
import { viewerText } from "../../src/viewer/viewerApi";
import { mockVirtuoso } from "../helpers/virtuoso";
import { content, isMarked, numbered, plainTokens, props } from "./fixtures";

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

const virtuoso = mockVirtuoso();

let CodeView: ComponentType<KindViewProps>;

beforeAll(async () => {
  CodeView = (await import("../../src/viewer/code/CodeView")).default;
});

beforeEach(() => {
  localStorage.clear();
  vi.mocked(viewerText).mockReset();
  vi.mocked(tokenize).mockImplementation((text: string) => Promise.resolve(plainTokens(text)));
});

afterEach(cleanup);

const showText = (text: string) => vi.mocked(viewerText).mockResolvedValue(content(text));
const scrollsSince = (before: number) => virtuoso.scrolls().slice(before);
const center = (index: number) => expect.objectContaining({ index, align: "center" });

function goToField(name: string): HTMLElement | null {
  return screen.queryByLabelText(name) ?? screen.queryByPlaceholderText(name);
}

function openGoTo(name: string): HTMLElement {
  if (!goToField(name)) {
    fireEvent.keyDown(screen.getByText("line 1"), { key: "g", code: "KeyG", ctrlKey: true });
  }
  const field = goToField(name);
  if (!field) throw new Error(`no field ${name}`);
  return field;
}

function goTo(value: string) {
  const field = openGoTo("Line (1–100)");
  fireEvent.change(field, { target: { value } });
  fireEvent.keyDown(field, { key: "Enter", code: "Enter" });
}

test("go_to_line", async () => {
  showText(numbered(100));
  const { container } = render(<CodeView {...props()} />);
  await screen.findByText("line 1");
  const before = virtuoso.scrolls().length;

  goTo("0");
  goTo("9999");
  expect(scrollsSince(before)).toEqual([]);
  expect(container.querySelector(".line-target")).toBeNull();

  goTo("40");
  await waitFor(() => expect(scrollsSince(before)).toContainEqual(center(39)));
  await waitFor(() => expect(isMarked(container, 40)).toBe(true));
  expect(isMarked(container, 39)).toBe(false);

  const field = openGoTo("Line (1–100)");
  fireEvent.keyDown(field, { key: "Escape", code: "Escape" });
  await waitFor(() => expect(goToField("Line (1–100)")).toBeNull());
});

test("link_line_is_centred_and_marked", async () => {
  showText(numbered(100));
  const before = virtuoso.scrolls().length;
  const { container, rerender } = render(<CodeView {...props({ line: 12 })} />);
  await screen.findByText("line 1");
  await waitFor(() => expect(scrollsSince(before)).toContainEqual(center(11)));
  await waitFor(() => expect(isMarked(container, 12)).toBe(true));
  expect(isMarked(container, 11)).toBe(false);

  const moved = virtuoso.scrolls().length;
  rerender(<CodeView {...props({ line: 30 })} />);
  await waitFor(() => expect(scrollsSince(moved)).toContainEqual(center(29)));
  await waitFor(() => expect(isMarked(container, 30)).toBe(true));
  expect(isMarked(container, 12)).toBe(false);
});

const findField = () => screen.queryByRole("searchbox") ?? screen.getByRole("textbox");

function openFind(): HTMLElement {
  const button = screen.getByRole("button", { name: "Find" });
  button.focus();
  fireEvent.click(button);
  return findField();
}

test("find_counts_and_moves", async () => {
  const lines = numbered(100).split("\n");
  for (const n of [5, 20, 70]) lines[n - 1] = `needle ${n}`;
  showText(lines.join("\n"));
  const { container } = render(<CodeView {...props()} />);
  await screen.findByText("line 1");

  const field = openFind();
  fireEvent.change(field, { target: { value: "needle" } });
  expect(await screen.findByText("1 of 3")).toBeInTheDocument();
  await waitFor(() => expect(container.querySelectorAll("mark[data-find]")).toHaveLength(2));
  const current = container.querySelectorAll("mark[data-find][data-current]");
  expect(current).toHaveLength(1);
  expect(current[0].textContent).toBe("needle");

  const before = virtuoso.scrolls().length;
  fireEvent.keyDown(field, { key: "Enter", code: "Enter" });
  expect(await screen.findByText("2 of 3")).toBeInTheDocument();
  await waitFor(() =>
    expect(scrollsSince(before)).toContainEqual(expect.objectContaining({ index: 19 })),
  );

  const back = virtuoso.scrolls().length;
  fireEvent.keyDown(field, { key: "Enter", code: "Enter", shiftKey: true });
  expect(await screen.findByText("1 of 3")).toBeInTheDocument();
  await waitFor(() =>
    expect(scrollsSince(back)).toContainEqual(expect.objectContaining({ index: 4 })),
  );

  fireEvent.keyDown(field, { key: "Escape", code: "Escape" });
  await waitFor(() => expect(screen.queryByText("1 of 3")).toBeNull());
  expect(container.querySelector("mark[data-find]")).toBeNull();
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "Find" }));
});

test("match_case", async () => {
  showText("Alpha alpha\nline 1");
  render(<CodeView {...props()} />);
  await screen.findByText("line 1");

  const field = openFind();
  fireEvent.change(field, { target: { value: "alpha" } });
  expect(await screen.findByText("1 of 2")).toBeInTheDocument();

  const matchCase = screen.getByRole("button", { name: "Match case" });
  expect(matchCase).toHaveAttribute("aria-pressed", "false");
  fireEvent.click(matchCase);
  expect(matchCase).toHaveAttribute("aria-pressed", "true");
  expect(await screen.findByText("1 of 1")).toBeInTheDocument();
});

test("wrap_toggle_is_kept", async () => {
  showText(numbered(3));
  const first = render(<CodeView {...props()} />);
  await screen.findByText("line 1");
  const wrap = screen.getByRole("button", { name: "Wrap lines" });
  expect(wrap).toHaveAttribute("aria-pressed", "false");

  fireEvent.keyDown(screen.getByText("line 1"), { key: "Ω", code: "KeyZ", altKey: true });
  await waitFor(() =>
    expect(screen.getByRole("button", { name: "Wrap lines" })).toHaveAttribute(
      "aria-pressed",
      "true",
    ),
  );
  expect(localStorage.getItem("peroun.viewer.wrap")).not.toBeNull();
  first.unmount();

  render(<CodeView {...props()} />);
  await screen.findByText("line 1");
  expect(screen.getByRole("button", { name: "Wrap lines" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
});
