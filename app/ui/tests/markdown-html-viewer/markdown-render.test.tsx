import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { MarkdownBody } from "../../src/viewer/markdown/MarkdownBody";
import { languageFor } from "../../src/viewer/tokens/languages";
import { viewerOpenRelative } from "../../src/viewer/viewerApi";
import { fakeFile } from "./helpers";

vi.mock("../../src/viewer/viewerApi", async (orig) =>
  (await import("./mocks")).viewerApiMock(orig),
);
vi.mock("../../src/api", async (orig) => (await import("./mocks")).apiMock(orig));
vi.mock("../../src/viewer/tokens/CodeBlock", async () => (await import("./mocks")).codeBlockMock());
vi.mock("../../src/viewer/tokens/languages", async (orig) =>
  (await import("./mocks")).languagesMock(orig),
);

const base = fakeFile();

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(viewerOpenRelative).mockRejectedValue("not in this test");
});
afterEach(cleanup);

test("markdown_renders_with_tables_and_tasks", () => {
  const md = [
    "| Name | Count |",
    "| --- | --: |",
    "| alpha | 1 |",
    "",
    "- [x] done item",
    "- [ ] open item",
    "",
    "A claim.[^1] And ~~gone~~.",
    "",
    '<script>alert("fake")</script>',
    "",
    "[^1]: The fake source.",
  ].join("\n");
  const { container } = render(<MarkdownBody text={md} base={base} openFile={vi.fn()} />);

  const table = screen.getByRole("table");
  expect(table.querySelectorAll("td")).toHaveLength(2);
  expect(screen.getByRole("cell", { name: "alpha" })).toBeInTheDocument();

  const boxes = screen.getAllByRole("checkbox") as HTMLInputElement[];
  expect(boxes).toHaveLength(2);
  expect(boxes.map((b) => b.checked)).toEqual([true, false]);

  expect(container.querySelector("section[data-footnotes], section.footnotes")).not.toBeNull();
  expect(container.textContent).toContain("The fake source.");
  expect(container.querySelector("del")?.textContent).toBe("gone");

  expect(container.querySelector("script")).toBeNull();
  expect(container.textContent).toContain("<script>");
});

test("percent_escapes_are_decoded", async () => {
  const md = "[n](my%20notes.md)\n\n![i](img/a%20b.png)\n\n[x](bad%zz.md)";
  render(<MarkdownBody text={md} base={base} openFile={vi.fn()} />);
  await waitFor(() => expect(viewerOpenRelative).toHaveBeenCalledWith("f-1", "img/a b.png"));

  fireEvent.click(screen.getByRole("button", { name: "n" }));
  await waitFor(() => expect(viewerOpenRelative).toHaveBeenCalledWith("f-1", "my notes.md"));

  fireEvent.click(screen.getByRole("button", { name: "x" }));
  await waitFor(() => expect(viewerOpenRelative).toHaveBeenCalledWith("f-1", "bad%zz.md"));
});

test("fenced_code_is_highlighted", () => {
  const md = "Intro.\n\n```ts\nconst fake: number = 1;\n```\n\nUse `inline` too.";
  const { container } = render(<MarkdownBody text={md} base={base} openFile={vi.fn()} />);
  const blocks = screen.getAllByTestId("code-block");
  expect(blocks).toHaveLength(1);
  expect(blocks[0]).toHaveAttribute("data-language", "typescript");
  expect(blocks[0].textContent).toContain("const fake: number = 1;");
  expect(vi.mocked(languageFor).mock.calls.some((call) => call[0] === "ts")).toBe(true);
  expect(container.querySelector("code")?.textContent).toBe("inline");
});
