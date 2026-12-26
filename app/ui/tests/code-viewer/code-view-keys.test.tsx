import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeAll, beforeEach, expect, test, vi } from "vitest";
import { tokenize } from "../../src/viewer/tokens/tokenize";
import type { KindViewProps } from "../../src/viewer/types";
import { viewerText } from "../../src/viewer/viewerApi";
import { mockVirtuoso } from "../helpers/virtuoso";
import { content, fakeFile, plainTokens, props } from "./fixtures";

vi.mock("../../src/viewer/viewerApi", () => ({ viewerText: vi.fn() }));
vi.mock("../../src/viewer/tokens/tokenize", () => ({ tokenize: vi.fn() }));

mockVirtuoso();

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

const goToField = () => screen.queryByLabelText(/^Line \(1/);

test("escape_closes_find_from_any_control", async () => {
  vi.mocked(viewerText).mockResolvedValue(content("alpha\nbeta"));
  render(<CodeView {...props()} />);
  await screen.findByText("alpha");
  const find = screen.getByRole("button", { name: "Find" });
  fireEvent.click(find);
  const matchCase = screen.getByRole("button", { name: "Match case" });
  matchCase.focus();
  fireEvent.keyDown(matchCase, { key: "Escape", code: "Escape" });
  expect(screen.queryByRole("searchbox", { name: "Find in file" })).toBeNull();
  expect(document.activeElement).toBe(find);
});

test("shortcut_letters_follow_the_layout", async () => {
  vi.mocked(viewerText).mockResolvedValue(content("line 1\nline 2"));
  render(<CodeView {...props()} />);
  const text = await screen.findByText("line 1");

  // A Latin layout that types another letter on the physical G key.
  fireEvent.keyDown(text, { key: "i", code: "KeyG", ctrlKey: true });
  expect(goToField()).toBeNull();

  fireEvent.keyDown(text, { key: "g", code: "KeyU", ctrlKey: true });
  expect(goToField()).not.toBeNull();
  fireEvent.keyDown(goToField() as HTMLElement, { key: "Escape", code: "Escape" });
  expect(goToField()).toBeNull();

  // A non-Latin layout falls back to the physical key.
  fireEvent.keyDown(text, { key: "п", code: "KeyG", ctrlKey: true });
  expect(goToField()).not.toBeNull();
});

test("long_lines_have_a_note", async () => {
  vi.mocked(viewerText).mockResolvedValue(content(`short\n${"x".repeat(10_001)}`));
  render(<CodeView {...props()} />);
  expect(await screen.findByText("Long lines are not highlighted")).toBeTruthy();
});

test("long_line_note_needs_a_grammar", async () => {
  vi.mocked(viewerText).mockResolvedValue(content(`short\n${"x".repeat(10_001)}`));
  render(<CodeView {...props({ file: fakeFile({ language: null, name: "notes" }) })} />);
  await screen.findByText("short");
  expect(screen.queryByText("Long lines are not highlighted")).toBeNull();
});
