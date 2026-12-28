import { cleanup } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { viewerBytes, viewerOpenRelative, viewerText } from "../../src/viewer/viewerApi";
import { findStatus, inlined, renderPage, styleText, tooltipOf } from "./harness";
import { dataUrl, HTML_ID, serve, siteTree, type Tree } from "./tree";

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

beforeEach(() => vi.clearAllMocks());
afterEach(cleanup);

const doc = (head: string, body: string) =>
  `<!doctype html><html><head><title>t</title>${head}</head><body>${body}</body></html>`;
const OUTSIDE_TREE: Tree = {
  "../outside/secret.css": ".secret { color: rgb(255, 0, 0); }\n",
  "../outside/secret.png": new Uint8Array([0x89, 0x50, 0x4e, 0x47, 9, 9]),
};

test("only_files_inside_the_root_load", async () => {
  const tree: Tree = { ...siteTree(), ...OUTSIDE_TREE };
  const page = doc(
    '<link rel="stylesheet" href="../outside/secret.css">',
    '<img id="out" src="../outside/secret.png" alt="a"><img id="in" src="img/pic.png" alt="b">',
  );
  const served = serve(page, tree);
  const { container } = renderPage();
  const { srcdoc, doc: out } = await inlined(container, page);

  expect(out.getElementById("in")?.getAttribute("src")).toBe(dataUrl(tree, "img/pic.png"));
  expect(out.getElementById("out")?.getAttribute("src")).toBe("../outside/secret.png");
  expect(srcdoc).not.toContain("rgb(255, 0, 0)");
  const refused = served.opens.filter((o) => o.path === null).map((o) => o.rel);
  expect(refused).toEqual(
    expect.arrayContaining(["../outside/secret.css", "../outside/secret.png"]),
  );
  for (const call of vi.mocked(viewerOpenRelative).mock.calls) expect(call[0]).toBe(HTML_ID);

  const line = await findStatus(/2 files not loaded \(outside the folder\)/);
  expect(tooltipOf(line)).toContain("secret.css");
  expect(tooltipOf(line)).toContain("secret.png");
  await findStatus(/\b1 files? loaded/);
});

test("remote_and_script_references_stay_out", async () => {
  const head = [
    '<link rel="stylesheet" href="https://fake.invalid/a.css">',
    '<link rel="stylesheet" href="//fake.invalid/b.css">',
    '<link rel="stylesheet" href="file:///fake/c.css">',
    '<link rel="stylesheet" href="HTTPS://FAKE.INVALID/d.css">',
    '<link rel="icon" href="img/pic-2x.png">',
    '<script src="js/app.js"></script>',
    "<style>.r { background: url(https://fake.invalid/r.png); }",
    ".p { background: url(//fake.invalid/p.png); }",
    ".j { background: url(javascript:fake); }",
    '@import "https://fake.invalid/i.css"; @import url(//fake.invalid/j.css);</style>',
  ].join("");
  const body = [
    '<img src="https://fake.invalid/x.png" alt="a"><img src="//fake.invalid/y.png" alt="b">',
    '<img src="data:image/png;base64,AAAA" alt="c"><img src="javascript:fake()" alt="d">',
    '<img src="file:///fake/e.png" alt="e"><img src="" alt="f"><img src="#only-a-fragment" alt="g">',
    '<img src="   " alt="h"><img srcset="https://fake.invalid/z.png 1x" alt="i">',
    '<iframe title="t" src="frame.html"></iframe><object title="o" data="img/pic-2x.png"></object>',
    '<embed title="e" src="img/pic-2x.png"><a href="other.html">fake</a>',
    '<video src="media/clip.mp4"><source src="media/clip.webm"><track src="media/clip.vtt"></video>',
    '<audio src="media/sound.mp3"><track src="media/sound.vtt"></audio>',
    '<script>parent.__ran = 1;</script><img id="ok" src="img/pic.png" alt="ok">',
  ].join("");
  const page = doc(head, body);
  const tree: Tree = { ...siteTree(), "media/clip.mp4": "fake", "media/sound.mp3": "fake" };
  const served = serve(page, tree);
  const { container } = renderPage();
  const { doc: out } = await inlined(container, page);
  await findStatus(/\b1 files? loaded/);

  expect(out.getElementById("ok")?.getAttribute("src")).toBe(dataUrl(tree, "img/pic.png"));
  expect(served.opens.map((o) => o.path)).toEqual(served.opens.map(() => "img/pic.png"));
  expect(served.opens.length).toBeGreaterThan(0);
  const probeIds = [...served.probes.keys()];
  for (const [id] of vi.mocked(viewerText).mock.calls) expect(id).toBe(HTML_ID);
  for (const [id] of vi.mocked(viewerBytes).mock.calls) expect(probeIds).toContain(id);
});

test("base_elements_are_removed", async () => {
  const tree = siteTree();
  const page = doc(
    '<base href="http://127.0.0.1:47801/base/">',
    '<base href="sub/"><img id="pic" src="img/pic.png" alt="a">',
  );
  const served = serve(page, tree);
  const { container } = renderPage();
  const { srcdoc, doc: out } = await inlined(container, page);
  expect(out.querySelectorAll("base")).toHaveLength(0);
  expect(srcdoc.toLowerCase()).not.toContain("<base");
  expect(out.getElementById("pic")?.getAttribute("src")).toBe(dataUrl(tree, "img/pic.png"));
  expect(served.opens.map((o) => o.path)).toEqual(served.opens.map(() => "img/pic.png"));
});

test("references_are_read_as_written", async () => {
  const pngBytes = (n: number) => new Uint8Array([0x89, 0x50, 0x4e, 0x47, n]);
  const tree: Tree = {
    ...siteTree(),
    "img/a b.png": pngBytes(1),
    "img/c%41.png": pngBytes(2),
    "img/cA.png": pngBytes(3),
    "css/s.css": ".from-s { background: url(../img/pic-2x.png); }\n",
  };
  const dataImg =
    "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgYGD4DwABBAEAfbLI3wAAAABJRU5ErkJggg==";
  const dataGif = "data:image/gif;base64,R0lGODlhAQABAAAAACw=";
  const dataSvg = "data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%3E%3C/svg%3E";
  const page = doc(
    '<base href="http://127.0.0.1:47801/base/"><link rel="stylesheet" href="css/s.css">' +
      `<style>.d { background: url(${dataGif}); } .e { background: url("${dataSvg}"); }</style>`,
    '<img id="spaced" src="img/a%20b.png?v=1#fake" alt="a">' +
      '<img id="once" src="img/c%2541.png" alt="b">' +
      '<img id="trimmed" src="  img/pic.png  " alt="c">' +
      `<img id="data" src="${dataImg}" alt="d">` +
      `<div id="styled" style="background: url(${dataGif})">x</div>`,
  );
  const served = serve(page, tree);
  const { container } = renderPage();
  const { doc: out } = await inlined(container, page);

  const opened = new Set(served.opens.map((o) => o.path));
  expect(opened).toEqual(
    new Set(["css/s.css", "img/pic-2x.png", "img/a b.png", "img/c%41.png", "img/pic.png"]),
  );
  expect(served.opens.every((o) => o.root === HTML_ID)).toBe(true);
  const attr = (id: string, name: string) => out.getElementById(id)?.getAttribute(name) ?? "";
  expect(attr("spaced", "src")).toBe(dataUrl(tree, "img/a b.png"));
  expect(attr("once", "src")).toBe(dataUrl(tree, "img/c%41.png"));
  expect(attr("trimmed", "src")).toBe(dataUrl(tree, "img/pic.png"));
  expect(attr("data", "src")).toBe(dataImg);
  expect(attr("styled", "style")).toContain(`url(${dataGif})`);
  const css = styleText(out);
  expect(css).toContain(`url(${dataGif})`);
  expect(css).toContain(`url("${dataSvg}")`);
  expect(css).toContain(dataUrl(tree, "img/pic-2x.png"));
  expect(css).not.toContain("127.0.0.1");
});
