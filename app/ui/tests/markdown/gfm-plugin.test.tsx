import { cleanup, render, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { MarkdownText } from "../../src/MarkdownText";
import remarkGfmParse from "../../src/markdownGfm";

vi.mock("../../src/api", () => ({
  resolvePath: vi.fn(() => Promise.resolve(null)),
  openPath: vi.fn(),
  revealPath: vi.fn(),
}));

afterEach(cleanup);

test("plugin_adds_parse_extensions_only", () => {
  const empty: Record<string, unknown[] | undefined> = {};
  remarkGfmParse.call({ data: () => empty });
  expect(empty.micromarkExtensions).toHaveLength(1);
  expect(empty.fromMarkdownExtensions).toHaveLength(1);
  expect(empty.toMarkdownExtensions).toBeUndefined();

  const before = { micromarkExtensions: ["m"], fromMarkdownExtensions: ["f"] };
  const data: Record<string, unknown[] | undefined> = { ...before };
  remarkGfmParse.call({ data: () => data });
  expect(data.micromarkExtensions?.[0]).toBe("m");
  expect(data.micromarkExtensions).toHaveLength(2);
  expect(data.fromMarkdownExtensions?.[0]).toBe("f");
  expect(data.fromMarkdownExtensions).toHaveLength(2);
});

test("footnotes_and_literal_autolinks_still_parse", async () => {
  const text = [
    "A claim.[^1]",
    "",
    "See https://example.test/a, www.example.test and mail team@example.test today.",
    "",
    "[^1]: The source.",
  ].join("\n");
  const { container } = render(<MarkdownText text={text} links={false} />);

  await waitFor(() =>
    expect(container.querySelector("section.footnotes, section[data-footnotes]")).not.toBeNull(),
  );
  expect(container.querySelector("sup")).not.toBeNull();
  expect(container.textContent).toContain("The source.");

  const inert = [...container.querySelectorAll("span.link")].map((s) => s.getAttribute("title"));
  expect(inert).toContain("https://example.test/a");
  expect(inert).toContain("http://www.example.test");
  expect(inert).toContain("mailto:team@example.test");
  expect(container.querySelector("a")).toBeNull();
});

test("table_alignment_and_nested_strikethrough_render", async () => {
  const text = ["| L | R |", "| :-- | --: |", "| ~~x~~ | **y** |"].join("\n");
  const { container } = render(<MarkdownText text={text} links={false} />);
  await waitFor(() => expect(container.querySelectorAll("td")).toHaveLength(2));
  const cells = [...container.querySelectorAll("td")];
  expect(cells[0].querySelector("del")?.textContent).toBe("x");
  expect(cells[1].getAttribute("style") ?? cells[1].getAttribute("align")).toMatch(/right/);
  expect(cells[1].querySelector("strong")?.textContent).toBe("y");
});
