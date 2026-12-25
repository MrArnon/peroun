import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { Suspense } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { splitFrontMatter } from "../../src/viewer/markdown/frontMatter";
import MarkdownView from "../../src/viewer/markdown/MarkdownView";
import { viewerText } from "../../src/viewer/viewerApi";
import { fakeFile, sourceToggle, text, viewProps } from "./helpers";
import { codeViewSpy } from "./mocks";

vi.mock("../../src/viewer/viewerApi", async (orig) =>
  (await import("./mocks")).viewerApiMock(orig),
);
vi.mock("../../src/api", async (orig) => (await import("./mocks")).apiMock(orig));
vi.mock("../../src/viewer/tokens/CodeBlock", async () => (await import("./mocks")).codeBlockMock());
vi.mock("../../src/viewer/tokens/languages", async (orig) =>
  (await import("./mocks")).languagesMock(orig),
);
vi.mock("../../src/viewer/code/CodeView", async () => (await import("./mocks")).codeViewMock());

const file = fakeFile();

beforeEach(() => vi.clearAllMocks());
afterEach(cleanup);

test("front_matter_is_a_code_block", async () => {
  vi.mocked(viewerText).mockResolvedValue(text("---\ntitle: a\n---\n# H\n\nBody.\n\n---\n\nEnd."));
  render(
    <Suspense fallback={null}>
      <MarkdownView {...viewProps(file)} />
    </Suspense>,
  );
  const heading = await screen.findByRole("heading", { name: "H" });
  expect(viewerText).toHaveBeenCalledWith("f-1");
  const blocks = screen.getAllByTestId("code-block");
  expect(blocks).toHaveLength(1);
  expect(blocks[0]).toHaveAttribute("data-language", "yaml");
  expect(blocks[0].textContent).toContain("title: a");
  expect(
    blocks[0].compareDocumentPosition(heading) & Node.DOCUMENT_POSITION_FOLLOWING,
  ).toBeTruthy();
  expect(document.querySelector("hr")).not.toBeNull();

  expect(splitFrontMatter("---\ntitle: a\n---\n# H").front?.trim()).toBe("title: a");
  expect(splitFrontMatter("---\ntitle: a\n---\n# H").body.trim()).toBe("# H");
  expect(splitFrontMatter("---\r\ntitle: a\r\n---\r\n# H").front?.trim()).toBe("title: a");
  const later = "# T\n\ntext\n\n---\n\nkey: 1\n\n---\n";
  expect(splitFrontMatter(later)).toEqual({ front: null, body: later });
  expect(splitFrontMatter("\n---\nk: v\n---\n").front).toBeNull();
});

test("source_toggle_shows_the_code_view", async () => {
  vi.mocked(viewerText).mockResolvedValue(text("# Rendered fake"));
  render(
    <Suspense fallback={null}>
      <MarkdownView {...viewProps(file)} />
    </Suspense>,
  );
  await screen.findByRole("heading", { name: "Rendered fake" });
  fireEvent.click(sourceToggle());

  expect(await screen.findByTestId("code-view")).toHaveTextContent("code view f-1");
  expect(codeViewSpy.mock.calls.at(-1)?.[0].file).toBe(file);
  expect(screen.queryByRole("heading", { name: "Rendered fake" })).toBeNull();

  fireEvent.click(sourceToggle());
  expect(await screen.findByRole("heading", { name: "Rendered fake" })).toBeInTheDocument();
  expect(screen.queryByTestId("code-view")).toBeNull();
});

test("reload_keeps_the_scroll_offset", async () => {
  const proto = Element.prototype;
  const real = Object.getOwnPropertyDescriptor(proto, "scrollTop");
  const height = Object.getOwnPropertyDescriptor(HTMLElement.prototype, "scrollHeight");
  if (!real?.get || !real.set) throw new Error("jsdom has no scrollTop accessor");
  const getTop = real.get;
  const setTop = real.set;
  const touched = new Set<Element>();
  let ours = false;
  Object.defineProperty(proto, "scrollTop", {
    configurable: true,
    get(this: Element) {
      if (!ours) touched.add(this);
      return getTop.call(this);
    },
    set(this: Element, v: number) {
      if (!ours) touched.add(this);
      setTop.call(this, v);
    },
  });
  Object.defineProperty(HTMLElement.prototype, "scrollHeight", {
    configurable: true,
    get: () => 4000,
  });
  try {
    const md = Array.from({ length: 80 }, (_, i) => `## Part ${i}\n\nFake paragraph ${i}.`).join(
      "\n\n",
    );
    vi.mocked(viewerText).mockResolvedValue(text(md));
    const { container, rerender } = render(
      <Suspense fallback={null}>
        <MarkdownView {...viewProps(file)} />
      </Suspense>,
    );
    const first = await screen.findByRole("heading", { name: "Part 0" });
    ours = true;
    for (
      let el: Element | null = first.parentElement;
      el && el !== container;
      el = el.parentElement
    ) {
      el.scrollTop = 400;
      fireEvent.scroll(el);
    }
    ours = false;
    touched.clear();

    rerender(
      <Suspense fallback={null}>
        <MarkdownView {...viewProps(file, { reloadKey: 1 })} />
      </Suspense>,
    );
    await waitFor(() => expect(viewerText).toHaveBeenCalledTimes(2));
    await waitFor(() => {
      const heading = screen.getByRole("heading", { name: "Part 0" });
      const chain: Element[] = [];
      for (let el = heading.parentElement; el && el !== container; el = el.parentElement) {
        chain.push(el);
      }
      const seen = chain.filter((el) => touched.has(el));
      ours = true;
      const tops = (seen.length > 0 ? seen : chain).map((el) => el.scrollTop);
      ours = false;
      expect(tops).toContain(400);
    });
  } finally {
    Object.defineProperty(proto, "scrollTop", real);
    if (height) Object.defineProperty(HTMLElement.prototype, "scrollHeight", height);
    else delete (HTMLElement.prototype as { scrollHeight?: number }).scrollHeight;
  }
});
