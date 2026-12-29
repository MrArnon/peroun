import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import pkg from "../../package.json";
import { LinkRoot } from "../../src/chat/FileLink";
import { MarkdownText } from "../../src/MarkdownText";

vi.mock("../../src/api", () => ({
  resolvePath: vi.fn(() => Promise.resolve(null)),
  openPath: vi.fn(),
  revealPath: vi.fn(),
}));

afterEach(cleanup);

test("gfm_still_renders_tables_strikethrough_tasks_and_autolinks", async () => {
  const text = [
    "| Name | Count |",
    "| --- | --- |",
    "| apples | 3 |",
    "",
    "This is ~~gone~~ now.",
    "",
    "- [x] done",
    "- [ ] later",
    "",
    "Visit www.example.test for more.",
  ].join("\n");
  const { container } = render(
    <LinkRoot.Provider value="/q/gfm">
      <MarkdownText text={text} links={false} />
    </LinkRoot.Provider>,
  );

  await waitFor(() => expect(container.querySelector("table")).not.toBeNull());
  const table = container.querySelector("table");
  expect(table?.querySelectorAll("th")).toHaveLength(2);
  expect(table?.textContent).toContain("apples");

  const del = container.querySelector("del");
  expect(del).not.toBeNull();
  expect(del?.textContent).toBe("gone");

  const boxes = screen.getAllByRole("checkbox");
  expect(boxes).toHaveLength(2);
  expect(boxes[0]).toBeChecked();
  expect(boxes[1]).not.toBeChecked();

  expect(container.textContent).toContain("www.example.test");
  expect(container.querySelector("a")).toBeNull();
});

test("no_stringify_half_in_dependencies", () => {
  const deps: Record<string, string> = pkg.dependencies;
  const dev: Record<string, string> = pkg.devDependencies;
  expect(Object.keys(deps)).not.toContain("remark-gfm");
  expect(Object.keys(dev)).not.toContain("remark-gfm");
  expect(deps["micromark-extension-gfm"]).toBe("^3.0.0");
  expect(deps["mdast-util-gfm"]).toBe("^3.1.0");
});
