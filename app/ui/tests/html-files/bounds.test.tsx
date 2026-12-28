import { cleanup, fireEvent, render, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { withCsp } from "../../src/viewer/frame/srcdoc";
import { cssRefs } from "../../src/viewer/html/cssUrls";
import { viewerOpenRelative } from "../../src/viewer/viewerApi";
import {
  findStatus,
  inlined,
  plain,
  renderPage,
  srcdocOf,
  statusLine,
  styleText,
  tooltipOf,
  view,
} from "./harness";
import { htmlFile, MISSING, OUTSIDE, serve, siteTree, type Tree } from "./tree";

vi.mock("../../src/viewer/viewerApi", async (orig) =>
  (await import("../markdown-html-viewer/mocks")).viewerApiMock(orig),
);
vi.mock("../../src/api", async (orig) =>
  (await import("../markdown-html-viewer/mocks")).apiMock(orig),
);
vi.mock("../../src/viewer/tokens/CodeBlock", async () =>
  (await import("../markdown-html-viewer/mocks")).codeBlockMock(),
);
vi.mock("../../src/viewer/code/CodeView", async () =>
  (await import("../markdown-html-viewer/mocks")).codeViewMock(),
);
vi.mock("../../src/viewer/html/cssUrls", async (orig) => {
  const real = (await orig()) as typeof import("../../src/viewer/html/cssUrls");
  return { ...real, cssRefs: vi.fn(real.cssRefs) };
});

const caps = vi.hoisted(() => ({}) as Record<string, number>);
vi.mock("../../src/viewer/html/limits", async (orig) => {
  const real = (await orig()) as Record<string, number>;
  const out: Record<string, unknown> = {};
  for (const key of Object.keys(real)) {
    Object.defineProperty(out, key, { enumerable: true, get: () => caps[key] ?? real[key] });
  }
  return out;
});

beforeEach(() => {
  vi.clearAllMocks();
  for (const key of Object.keys(caps)) delete caps[key];
});
afterEach(cleanup);

const doc = (head: string, body: string) =>
  `<!doctype html><html><head><title>t</title>${head}</head><body>${body}</body></html>`;

// As the core answers: a missing file is refused with the same line as one outside the root.
function refuseMissingAsOutside() {
  const served = vi.mocked(viewerOpenRelative).getMockImplementation();
  if (!served) throw new Error("no open mock");
  vi.mocked(viewerOpenRelative).mockImplementation(async (root, rel) => {
    try {
      return await served(root, rel);
    } catch (e) {
      throw e === MISSING ? OUTSIDE : e;
    }
  });
}

test("a_missing_file_inside_the_folder_reads_not_found", async () => {
  const tree = siteTree();
  const page = doc(
    "",
    '<img src="img/pic.png" alt="a"><img src="img/none.png" alt="b">' +
      '<img src="../gone.png" alt="c"><img src="../../far.png" alt="d">',
  );
  serve(page, tree);
  refuseMissingAsOutside();
  const { container } = renderPage(htmlFile("sub/page.html"));
  await inlined(container, page);
  const missing = await findStatus(/\b2 files not loaded \(not found\)/);
  expect(tooltipOf(missing)).toContain("img/none.png");
  expect(tooltipOf(missing)).toContain("../gone.png");
  const outside = await findStatus(/\b1 file not loaded \(outside the folder\)/);
  expect(tooltipOf(outside)).toContain("../../far.png");
});

test("a_page_without_a_place_in_the_root_counts_refusals_outside", async () => {
  const page = doc("", '<img src="img/pic.png" alt="a"><img src="img/none.png" alt="b">');
  serve(page, siteTree());
  refuseMissingAsOutside();
  const { container } = renderPage({ ...htmlFile(), relative: null });
  await inlined(container, page);
  await findStatus(/\b1 file not loaded \(outside the folder\)/);
  expect(statusLine(/not found/)).toBeNull();
});

test("a_sheet_imported_many_times_is_read_and_written_once", async () => {
  caps.HTML_SRCDOC_MAX = 100_000;
  const b = `.repeat-marker { margin: 1px; }\n${"/* filler */ ".repeat(800)}`;
  const tree: Tree = { "css/a.css": '@import "b.css";'.repeat(20_000), "css/b.css": b };
  const page = doc('<link rel="stylesheet" href="css/a.css">', "<p>fake</p>");
  const served = serve(page, tree);
  const { container } = renderPage();
  await findStatus(/Too large to show with its files/);
  await plain(container, page);
  expect(served.readsOf("css/b.css")).toBe(1);
  expect(vi.mocked(cssRefs).mock.calls.filter(([css]) => css === b)).toHaveLength(1);
});

test("one_image_used_often_stops_at_the_srcdoc_cap", async () => {
  caps.HTML_SRCDOC_MAX = 50_000;
  const tree: Tree = { "img/big.png": new Uint8Array(1500).fill(7) };
  const page = doc("", '<img src="img/big.png" alt="a">'.repeat(500));
  const served = serve(page, tree);
  const { container } = renderPage();
  await findStatus(/Too large to show with its files/);
  await plain(container, page);
  expect(served.readsOf("img/big.png")).toBe(1);
});

test("references_past_the_file_cap_are_not_opened", async () => {
  caps.HTML_FILES_MAX = 1;
  const urls = Array.from(
    { length: 50 },
    (_, i) => `.i${i} { background: url(../img/n${i}.png); }`,
  );
  const page = doc('<link rel="stylesheet" href="css/a.css">', "<p>fake</p>");
  serve(page, { "css/a.css": urls.join("\n") });
  const { container } = renderPage();
  await inlined(container, page);
  await findStatus(/\b50 files not loaded \(too large\)/);
  expect(viewerOpenRelative).toHaveBeenCalledTimes(1);
});

test("opens_are_bounded_when_nothing_loads", async () => {
  caps.HTML_FILES_MAX = 2;
  const missing = Array.from({ length: 20 }, (_, i) => `<img src="img/no${i}.png" alt="${i}">`);
  const page = doc("", `<img src="img/pic.png" alt="ok">${missing.join("")}`);
  serve(page, siteTree());
  const { container } = renderPage();
  await inlined(container, page);
  await findStatus(/\b7 files not loaded \(not found\)/);
  await findStatus(/\b13 files not loaded \(too large\)/);
  expect(viewerOpenRelative).toHaveBeenCalledTimes(8);
});

test("import_media_lists_are_kept_and_layers_left_as_written", async () => {
  const tree: Tree = {
    "css/print.css": ".print-marker { margin: 1px; }\n",
    "css/layer.css": ".layer-marker { margin: 2px; }\n",
    "css/plain.css": ".plain-marker { margin: 3px; }\n",
  };
  const page = doc(
    '<style>@import "css/print.css" print and (min-width: 1px); @import url("css/layer.css") layer(base); @import "css/plain.css";</style>',
    "<p>fake</p>",
  );
  const served = serve(page, tree);
  const { container } = renderPage();
  const css = styleText((await inlined(container, page)).doc);
  expect(css).toMatch(/@media print and \(min-width: 1px\) \{\s*\.print-marker/);
  expect(css).toContain('@import url("css/layer.css") layer(base);');
  expect(css).not.toContain(".layer-marker");
  expect(css).toContain(".plain-marker");
  expect(css).not.toMatch(/@media[^{]*\{\s*\.plain-marker/);
  expect(served.openedPaths()).not.toContain("css/layer.css");
});

test("alternate_stylesheets_stay_as_written", async () => {
  const tree: Tree = {
    ...siteTree(),
    "css/alt.css": ".alt-marker { margin: 1px; }\n",
  };
  const page = doc(
    '<link rel="alternate stylesheet" title="Other" href="css/alt.css">',
    '<img src="img/pic.png" alt="a">',
  );
  const served = serve(page, tree);
  const { container } = renderPage();
  const { doc: out } = await inlined(container, page);
  expect(out.querySelector('link[href="css/alt.css"]')).not.toBeNull();
  expect(styleText(out)).not.toContain(".alt-marker");
  expect(served.openedPaths()).not.toContain("css/alt.css");
});

test("skipped_names_reach_the_keyboard_and_screen_readers", async () => {
  const page = doc("", '<img src="img/pic.png" alt="a"><img src="img/none.png" alt="b">');
  serve(page, siteTree());
  const { container } = renderPage();
  await inlined(container, page);
  const line = await findStatus(/\b1 file not loaded \(not found\)/);
  expect(line.tabIndex).toBe(0);
  const described = document.getElementById(line.getAttribute("aria-describedby") ?? "");
  expect(described?.textContent).toContain("img/none.png");
  expect(tooltipOf(line)).toContain("img/none.png");
});

test("counts_wait_for_a_new_read_after_reload", async () => {
  const tree = siteTree();
  const page = doc("", '<img src="img/pic.png" alt="a">');
  serve(page, tree);
  const file = htmlFile();
  const { container, rerender } = render(view(file, { reloadKey: 0 }));
  await inlined(container, page);
  await findStatus(/\b1 file loaded/);
  const served = vi.mocked(viewerOpenRelative).getMockImplementation();
  if (!served) throw new Error("no open mock");
  let release = () => {};
  const held = new Promise<void>((resolve) => {
    release = resolve;
  });
  vi.mocked(viewerOpenRelative).mockImplementation(async (root, rel) => {
    await held;
    return served(root, rel);
  });
  rerender(view(file, { reloadKey: 1 }));
  await findStatus(/Loading files/);
  expect(statusLine(/files? loaded/)).toBeNull();
  expect(srcdocOf(container)).not.toBe(withCsp(page));
  release();
  await findStatus(/\b1 file loaded/);
  await waitFor(() => expect(statusLine(/Loading files/)).toBeNull());
});

test("switching_off_hides_the_loading_line", async () => {
  const page = doc("", '<img src="img/pic.png" alt="a">');
  serve(page, siteTree());
  const { container, getByRole } = renderPage();
  await inlined(container, page);
  fireEvent.click(getByRole("button", { name: "Without its files" }));
  await plain(container, page);
  expect(statusLine(/Loading files|files? loaded/)).toBeNull();
  fireEvent.click(getByRole("button", { name: "With its files" }));
  await inlined(container, page);
  await findStatus(/\b1 file loaded/);
});
