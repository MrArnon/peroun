import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import DocxView from "../../src/viewer/office/DocxView";
import { renderDocx } from "../../src/viewer/office/docxLibrary";
import PptxView from "../../src/viewer/office/PptxView";
import { slidesRead, viewerBytes } from "../../src/viewer/viewerApi";
import { allElements, deck, docxFile, pptxFile, slide, viewProps } from "../office-viewer/helpers";

vi.mock("../../src/viewer/viewerApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/viewerApi")>()),
  viewerBytes: vi.fn(),
  slidesRead: vi.fn(),
}));
vi.mock("../../src/api", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/api")>()),
  viewerOpenDefault: vi.fn(),
}));
vi.mock("../../src/viewer/office/docxLibrary", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/office/docxLibrary")>()),
  renderDocx: vi.fn(),
}));

const page = (text: string) =>
  `<section class="docx-wrapper"><section class="docx"><p>${text}</p>` +
  `<a href="https://${text}.test">${text}</a></section></section>`;

beforeEach(() => {
  vi.mocked(viewerBytes).mockReset().mockResolvedValue(new ArrayBuffer(16));
  vi.mocked(renderDocx).mockReset();
  vi.mocked(slidesRead).mockReset();
});

afterEach(cleanup);

const shadow = (container: HTMLElement) => {
  const host = allElements(container).find((el) => el.shadowRoot);
  if (!host?.shadowRoot) throw new Error("no shadow root");
  return host.shadowRoot;
};

test("a_late_older_render_never_replaces_the_newer_pages", async () => {
  let finishFirst: () => void = () => {};
  vi.mocked(renderDocx)
    .mockImplementationOnce(async (_bytes, body, styles) => {
      await new Promise<void>((resolve) => {
        finishFirst = resolve;
      });
      styles.innerHTML = "<style>p { color: red }</style>";
      body.innerHTML = page("older");
    })
    .mockImplementationOnce(async (_bytes, body) => {
      body.innerHTML = page("newer");
    });
  const view = render(<DocxView {...viewProps(docxFile)} />);
  await waitFor(() => expect(renderDocx).toHaveBeenCalledTimes(1));
  view.rerender(<DocxView {...viewProps(docxFile, 1)} />);
  await waitFor(() => expect(renderDocx).toHaveBeenCalledTimes(2));
  const root = shadow(view.container);
  await waitFor(() => expect(root.textContent).toContain("newer"));
  await act(async () => finishFirst());
  expect(root.textContent).toContain("newer");
  expect(root.textContent).not.toContain("older");
  expect(root.querySelector("style")?.textContent).not.toContain("color: red");
  const links = root.querySelectorAll("a");
  expect(links).toHaveLength(1);
  expect(links[0].hasAttribute("href")).toBe(false);
  expect(links[0].getAttribute("title")).toBe("https://newer.test");
});

test("docx_zoom_buttons_form_one_group", async () => {
  vi.mocked(renderDocx).mockImplementation(async (_bytes, body) => {
    body.innerHTML = page("one");
  });
  render(<DocxView {...viewProps(docxFile)} />);
  const group = screen.getByRole("group", { name: "Zoom" });
  expect(group).toContainElement(screen.getByRole("button", { name: "Fit width" }));
  expect(group).toContainElement(screen.getByRole("button", { name: "100%" }));
});

test("docx_failure_is_announced", async () => {
  vi.mocked(renderDocx).mockRejectedValue(new Error("fake failure"));
  render(<DocxView {...viewProps(docxFile)} />);
  const alert = await screen.findByRole("alert");
  expect(alert).toHaveTextContent("This document could not be shown");
});

test("a_refusal_after_a_read_drops_the_old_outline", async () => {
  vi.mocked(slidesRead)
    .mockResolvedValueOnce(deck([slide(1), slide(2)]))
    .mockRejectedValueOnce("Fake refusal");
  const view = render(<PptxView {...viewProps(pptxFile)} />);
  expect(await screen.findAllByRole("article")).toHaveLength(2);
  view.rerender(<PptxView {...viewProps(pptxFile, 1)} />);
  expect(await screen.findByRole("alert")).toHaveTextContent("Fake refusal");
  expect(screen.queryAllByRole("article")).toHaveLength(0);
});
