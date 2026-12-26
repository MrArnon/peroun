import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { viewerClose } from "../../src/api";
import { MarkdownBody, slug } from "../../src/viewer/markdown/MarkdownBody";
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

beforeEach(() => vi.clearAllMocks());
afterEach(cleanup);

test("relative_links_open_in_a_viewer", async () => {
  const probe = fakeFile({ id: "p-9", path: "/fake/root/docs/b.md", name: "b.md" });
  vi.mocked(viewerOpenRelative).mockResolvedValueOnce(probe);
  const openFile = vi.fn();
  const { container } = render(
    <MarkdownBody text="See [b](docs/b.md#x) here." base={base} openFile={openFile} />,
  );
  expect(container.querySelector("a[href]")).toBeNull();

  fireEvent.click(screen.getByRole("button", { name: "b" }));
  await waitFor(() => expect(openFile).toHaveBeenCalledWith("/fake/root/docs/b.md", {}));
  expect(viewerOpenRelative).toHaveBeenCalledWith("f-1", "docs/b.md");
  expect(viewerClose).toHaveBeenCalledWith("p-9");
  const opened = vi.mocked(viewerOpenRelative).mock.invocationCallOrder[0];
  const closed = vi.mocked(viewerClose).mock.invocationCallOrder[0];
  expect(opened).toBeLessThan(closed);
  expect(closed).toBeLessThan(openFile.mock.invocationCallOrder[0]);

  vi.mocked(viewerOpenRelative).mockRejectedValueOnce("outside the root");
  fireEvent.click(screen.getByRole("button", { name: "b" }));
  expect(await screen.findByText("Peroun cannot open this file here")).toBeInTheDocument();
  expect(openFile).toHaveBeenCalledTimes(1);
  expect(viewerClose).toHaveBeenCalledTimes(1);
});

test("anchor_links_scroll", () => {
  const scrolled = vi.fn();
  const original = Element.prototype.scrollIntoView;
  Element.prototype.scrollIntoView = scrolled;
  try {
    const md = "[x](#setup-steps)\n\n## Intro\n\nText.\n\n## Setup steps\n\nMore.";
    render(<MarkdownBody text={md} base={base} openFile={vi.fn()} />);
    const heading = screen.getByRole("heading", { name: "Setup steps" });
    expect(heading).toHaveAttribute("id", "setup-steps");

    fireEvent.click(screen.getByRole("button", { name: "x" }));
    expect(scrolled).toHaveBeenCalledTimes(1);
    expect(scrolled.mock.contexts[0]).toBe(heading);
    expect(viewerOpenRelative).not.toHaveBeenCalled();
  } finally {
    Element.prototype.scrollIntoView = original;
  }
  expect(slug("Setup, steps!")).toBe("setup-steps");
  expect(slug("Setup steps")).toBe("setup-steps");
});

test("other_links_are_inert", () => {
  const md = "[w](https://x.test) [m](mailto:someone@x.test) [p](//x.test)";
  const { container } = render(<MarkdownBody text={md} base={base} openFile={vi.fn()} />);
  for (const [label, address] of [
    ["w", "https://x.test"],
    ["m", "mailto:someone@x.test"],
    ["p", "//x.test"],
  ]) {
    const el = container.querySelector(`[title="${address}"]`);
    expect(el?.textContent).toBe(label);
    expect(screen.queryByRole("button", { name: label })).toBeNull();
  }
  expect(container.querySelector("a[href]")).toBeNull();

  cleanup();
  const inert = render(<MarkdownBody text="[r](docs/r.md)" base={null} openFile={vi.fn()} />);
  expect(screen.queryByRole("button", { name: "r" })).toBeNull();
  expect(inert.container.querySelector("a[href]")).toBeNull();
  expect(inert.container.textContent).toContain("r");
});
