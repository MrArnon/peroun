import { cleanup } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { viewerBytes, viewerText } from "../../src/viewer/viewerApi";
import { findStatus, inlined, renderPage, styleText } from "./harness";
import { dataUrl, serve, sitePage, siteTree, type Tree } from "./tree";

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

const doc = (head: string, body = "<p>fake</p>") =>
  `<!doctype html><html><head><title>t</title>${head}</head><body>${body}</body></html>`;
const count = (hay: string, needle: string) => hay.split(needle).length - 1;

test("stylesheets_are_inlined", async () => {
  const tree: Tree = {
    ...siteTree(),
    "css/a.css": ".fake-a { color: rgb(1, 2, 3); }\n",
    "css/upper.css": '.fake-upper { content: "</STYLE><img src=x>"; }\n',
  };
  const page = doc(
    '<link rel="stylesheet" href="css/a.css"><link rel="stylesheet" href="css/upper.css">' +
      '<link rel="stylesheet" href="css/closer.css">',
  );
  const served = serve(page, tree);
  const { container } = renderPage();
  const { srcdoc, doc: out } = await inlined(container, page);

  expect(out.querySelectorAll('link[rel~="stylesheet"]')).toHaveLength(0);
  const styles = [...out.querySelectorAll("style")].map((s) => s.textContent ?? "");
  const a = styles.findIndex((s) => s.includes(".fake-a") && s.includes("rgb(1, 2, 3)"));
  const upper = styles.findIndex((s) => s.includes(".fake-upper"));
  const closer = styles.findIndex((s) => s.includes(".closer"));
  expect(a).toBeGreaterThanOrEqual(0);
  expect(upper).toBeGreaterThan(a);
  expect(closer).toBeGreaterThan(upper);
  expect(styles[upper]).toMatch(/<\\\/style><img src=x>/i);
  expect(styles[closer]).toMatch(/<\\\/style><script>parent\.__ran = 4<\/script>/i);

  expect(out.querySelectorAll("img")).toHaveLength(0);
  expect(out.querySelectorAll("script")).toHaveLength(0);
  expect(srcdoc.toLowerCase()).not.toContain("</style><img");
  expect(srcdoc.toLowerCase()).not.toContain("</style><script");

  for (const path of ["css/a.css", "css/upper.css", "css/closer.css"]) {
    expect(served.openedPaths()).toContain(path);
    const ids = [...served.probes].filter(([, p]) => p === path).map(([id]) => id);
    expect(vi.mocked(viewerText).mock.calls.some(([id]) => ids.includes(id))).toBe(true);
    expect(vi.mocked(viewerBytes).mock.calls.some(([id]) => ids.includes(id))).toBe(false);
  }
});

test("imports_follow_three_levels", async () => {
  const tree: Tree = {
    "css/a.css": '@import "b.css";\n.lv0 { margin: 0px; }\n',
    "css/b.css": '@import url("sub/c.css");\n.lv1 { margin: 1px; }\n',
    "css/sub/c.css": "@import 'd.css';\n.lv2 { margin: 2px; }\n",
    "css/sub/d.css": '@import "e.css";\n.lv3 { margin: 3px; }\n',
    "css/sub/e.css": ".lv4 { margin: 4px; }\n",
  };
  const page = doc('<link rel="stylesheet" href="css/a.css">');
  const served = serve(page, tree);
  const first = renderPage();
  const { doc: out } = await inlined(first.container, page);
  const css = styleText(out);
  for (const level of [".lv0", ".lv1", ".lv2", ".lv3"]) expect(count(css, level)).toBe(1);
  expect(css).not.toContain(".lv4");
  expect(css.indexOf(".lv3")).toBeLessThan(css.indexOf(".lv2"));
  expect(css.indexOf(".lv2")).toBeLessThan(css.indexOf(".lv1"));
  expect(css.indexOf(".lv1")).toBeLessThan(css.indexOf(".lv0"));
  expect(served.openedPaths()).not.toContain("css/sub/e.css");
  expect(served.opens.every((o) => o.path !== null)).toBe(true);
  first.unmount();

  vi.clearAllMocks();
  const cycle: Tree = {
    "css/x.css": '@import "y.css";\n.cx { margin: 5px; }\n',
    "css/y.css": '@import "x.css";\n.cy { margin: 6px; }\n',
  };
  const cyclePage = doc('<link rel="stylesheet" href="css/x.css">');
  serve(cyclePage, cycle);
  const second = renderPage();
  const { doc: looped } = await inlined(second.container, cyclePage);
  const loopedCss = styleText(looped);
  expect(count(loopedCss, ".cx")).toBe(1);
  expect(count(loopedCss, ".cy")).toBe(1);
  expect(loopedCss.indexOf(".cy")).toBeLessThan(loopedCss.indexOf(".cx"));
});

test("css_urls_become_data_urls", async () => {
  const tree = siteTree();
  const pic = dataUrl(tree, "img/pic.png");
  const pic2 = dataUrl(tree, "img/pic-2x.png");
  const page = sitePage("escapes.html");
  serve(page, tree);
  const first = renderPage();
  const { doc: out } = await inlined(first.container, page);
  const expected: Record<string, string> = { e1: pic, e2: pic, e3: pic, e4: pic, e5: pic2 };
  for (const [label, url] of Object.entries(expected)) {
    const p = [...out.querySelectorAll("p")].find((el) => el.textContent === label);
    const style = p?.getAttribute("style") ?? "";
    expect(style, label).toContain(url);
    expect(style, label).not.toMatch(/pic(-2x)?\.png/);
  }
  first.unmount();

  vi.clearAllMocks();
  const sheets: Tree = { ...tree, "css/plain.css": ".plain-marker { color: rgb(4, 5, 6); }\n" };
  const forms = [
    "@import url(css/plain.css);",
    '.q1 { background: url("img/pic.png"); }',
    ".q2 { background: url('img/pic-2x.png'); }",
    ".u1 { background: url(img/pic.png); }",
    ".u2 { background: url(  img/pic-2x.png  ); }",
    ".up { background: URL(img/pic.png); }",
    '.is { background: image-set("img/pic.png" 1x, "img/pic-2x.png" 2x); }',
    '.wis { background: -webkit-image-set("img/pic-2x.png" 1x); }',
  ].join("\n");
  const stylePage = doc(`<style>${forms}</style>`);
  const served = serve(stylePage, sheets);
  const second = renderPage();
  const { doc: styled } = await inlined(second.container, stylePage);
  const css = styleText(styled);
  expect(css).toContain(".plain-marker");
  expect(css).not.toContain("css/plain.css");
  expect(css).not.toMatch(/pic(-2x)?\.png/);
  expect(count(css, pic)).toBe(4);
  expect(count(css, pic2)).toBe(4);
  expect(served.openedPaths()).toContain("css/plain.css");
});

const png = (n: number) => new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, n]);

test("images_srcset_and_posters", async () => {
  const tree: Tree = {
    ...siteTree(),
    "img/one.png": png(1),
    "img/two.png": png(2),
    "img/three.png": png(3),
    "img/dot.svg": '<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"></svg>',
    "img/not-image.png": png(4),
  };
  const remoteFirst = "http://127.0.0.1:47801/first.png 1x, img/three.png 2x";
  const page = doc(
    "",
    '<img id="plain" src="img/pic.png" alt="a">' +
      '<img id="srcset" srcset="img/one.png 1x, img/two.png 2x" alt="b">' +
      `<img id="remote-first" srcset="${remoteFirst}" alt="c">` +
      '<picture><source id="source" srcset="img/pic-2x.png"><img id="inner" src="img/one.png" alt="d"></picture>' +
      '<input id="input" type="image" src="img/pic.png" alt="e">' +
      '<video id="video" poster="img/pic-2x.png" src="media/clip.mp4"></video>' +
      '<svg width="8" height="8"><image id="svg-href" href="img/pic.png" width="8" height="8"/>' +
      '<image id="svg-xlink" xlink:href="img/pic-2x.png" width="8" height="8"/></svg>' +
      '<img id="svg-file" src="img/dot.svg" alt="f"><img id="not-image" src="img/not-image.png" alt="g">',
  );
  const served = serve(page, tree, { "img/not-image.png": "code" });
  const { container } = renderPage();
  const { doc: out } = await inlined(container, page);
  const attr = (id: string, name: string) => out.getElementById(id)?.getAttribute(name) ?? "";
  const pic = dataUrl(tree, "img/pic.png");
  const pic2 = dataUrl(tree, "img/pic-2x.png");

  expect(attr("plain", "src")).toBe(pic);
  expect(attr("srcset", "srcset").startsWith(dataUrl(tree, "img/one.png"))).toBe(true);
  expect(attr("remote-first", "srcset")).toBe(remoteFirst);
  expect(attr("source", "srcset").startsWith(pic2)).toBe(true);
  expect(attr("inner", "src")).toBe(dataUrl(tree, "img/one.png"));
  expect(attr("input", "src")).toBe(pic);
  expect(attr("video", "poster")).toBe(pic2);
  expect(attr("video", "src")).toBe("media/clip.mp4");
  expect(attr("svg-href", "href")).toBe(pic);
  expect(attr("svg-xlink", "xlink:href")).toBe(pic2);
  expect(attr("svg-file", "src")).toMatch(/^data:image\/svg\+xml;base64,/);
  expect(attr("svg-file", "src")).toBe(dataUrl(tree, "img/dot.svg"));

  const opened = served.openedPaths();
  expect(opened).not.toContain("img/two.png");
  expect(opened).not.toContain("img/three.png");
  expect(opened).not.toContain("media/clip.mp4");
  const notImage = [...served.probes].find(([, p]) => p === "img/not-image.png")?.[0];
  expect(notImage).toBeDefined();
  expect(vi.mocked(viewerBytes).mock.calls.some(([id]) => id === notImage)).toBe(false);
  expect(attr("not-image", "src")).toBe("img/not-image.png");
  await findStatus(/files? loaded/);
});

test("fonts_load_through_font_face", async () => {
  const tree: Tree = {
    ...siteTree(),
    "fonts/fake.woff": "wOFF fake font bytes, not a real font\n",
    "fonts/fake.otf": "OTTO fake font bytes, not a real font\n",
    "css/fonts.css":
      '@font-face { font-family: FakeSheet; src: url(../fonts/fake.ttf) format("truetype"); }\n',
  };
  const faces = [
    '@font-face { font-family: Fake; src: url("fonts/fake.woff2") format("woff2"), url(fonts/fake.ttf); }',
    "@font-face { font-family: FakeTwo; src: local(Nope), url(fonts/fake.woff) format(\"woff\"), url('fonts/fake.otf'); }",
  ].join("\n");
  const page = doc(`<style>${faces}</style><link rel="stylesheet" href="css/fonts.css">`);
  const served = serve(page, tree);
  const { container } = renderPage();
  const { doc: out } = await inlined(container, page);
  const css = styleText(out);
  for (const path of ["fonts/fake.woff2", "fonts/fake.ttf", "fonts/fake.woff", "fonts/fake.otf"]) {
    expect(css, path).toContain(dataUrl(tree, path));
    expect(css, path).not.toContain(path);
  }
  expect(css).toContain("local(Nope)");
  expect(count(css, dataUrl(tree, "fonts/fake.ttf"))).toBe(2);
  for (const path of ["fonts/fake.woff2", "fonts/fake.ttf", "fonts/fake.woff", "fonts/fake.otf"]) {
    expect(served.readsOf(path), path).toBeGreaterThan(0);
  }
  const fontIds = [...served.probes].filter(([, p]) => p.startsWith("fonts/")).map(([id]) => id);
  expect(vi.mocked(viewerText).mock.calls.some(([id]) => fontIds.includes(id))).toBe(false);
});
