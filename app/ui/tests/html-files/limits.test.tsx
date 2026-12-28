import { cleanup, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { withCsp } from "../../src/viewer/frame/srcdoc";
import { viewerBytes } from "../../src/viewer/viewerApi";
import {
  findStatus,
  inlined,
  renderPage,
  srcdocOf,
  statusLine,
  styleText,
  tooltipOf,
} from "./harness";
import { dataUrl, serve, type Tree } from "./tree";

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
const sized = (n: number, fill: number) => new Uint8Array(n).fill(fill);
const imgs = (names: string[]) =>
  names.map((name, i) => `<img id="i${i}" src="img/${name}" alt="${name}">`).join("");

async function images(tree: Tree, names: string[]) {
  vi.clearAllMocks();
  const page = doc("", imgs(names));
  const served = serve(page, tree);
  const view = renderPage();
  const { doc: out } = await inlined(view.container, page);
  const src = (i: number) => out.getElementById(`i${i}`)?.getAttribute("src") ?? "";
  return { out, served, src, view };
}

async function tooLarge(count: number, name: string) {
  const line = await findStatus(new RegExp(`\\b${count} files? not loaded \\(too large\\)`));
  expect(tooltipOf(line)).toContain(name);
}

const sheet = (marker: string, length: number) => {
  const text = `.${marker} { margin: 0px; }`;
  return text + " ".repeat(length - text.length);
};

test("html_limits_hold", async () => {
  const four: Tree = {};
  for (let i = 0; i < 4; i += 1) four[`img/f${i}.png`] = sized(4, i + 1);
  caps.HTML_FILES_MAX = 3;
  let run = await images(four, ["f0.png", "f1.png", "f2.png"]);
  for (let i = 0; i < 3; i += 1) expect(run.src(i)).toBe(dataUrl(four, `img/f${i}.png`));
  await findStatus(/\b3 files loaded/);
  expect(statusLine(/not loaded/)).toBeNull();
  cleanup();
  run = await images(four, ["f0.png", "f1.png", "f2.png", "f3.png"]);
  for (let i = 0; i < 3; i += 1) expect(run.src(i)).toBe(dataUrl(four, `img/f${i}.png`));
  expect(run.src(3)).toBe("img/f3.png");
  await tooLarge(1, "f3.png");
  cleanup();
  delete caps.HTML_FILES_MAX;

  caps.HTML_FILE_MAX = 10;
  const each: Tree = { "img/at.png": sized(10, 1), "img/over.png": sized(11, 2) };
  run = await images(each, ["at.png", "over.png"]);
  expect(run.src(0)).toBe(dataUrl(each, "img/at.png"));
  expect(run.src(1)).toBe("img/over.png");
  await tooLarge(1, "over.png");
  cleanup();
  delete caps.HTML_FILE_MAX;

  caps.HTML_FILES_TOTAL = 25;
  const total: Tree = {
    "img/t0.png": sized(10, 1),
    "img/t1.png": sized(10, 2),
    "img/t2.png": sized(5, 3),
    "img/t3.png": sized(6, 4),
  };
  run = await images(total, ["t0.png", "t1.png", "t2.png"]);
  for (let i = 0; i < 3; i += 1) expect(run.src(i)).toBe(dataUrl(total, `img/t${i}.png`));
  await findStatus(/\b3 files loaded/);
  expect(statusLine(/not loaded/)).toBeNull();
  cleanup();
  run = await images(total, ["t0.png", "t1.png", "t3.png"]);
  expect(run.src(0)).toBe(dataUrl(total, "img/t0.png"));
  expect(run.src(1)).toBe(dataUrl(total, "img/t1.png"));
  expect(run.src(2)).toBe("img/t3.png");
  await tooLarge(1, "t3.png");
  cleanup();
  delete caps.HTML_FILES_TOTAL;

  caps.HTML_CSS_MAX = 40;
  vi.clearAllMocks();
  const sheets: Tree = { "css/at.css": sheet("at-cap", 40), "css/over.css": sheet("over-cap", 41) };
  const sheetPage = doc(
    '<link rel="stylesheet" href="css/at.css"><link rel="stylesheet" href="css/over.css">',
    "<p>fake</p>",
  );
  serve(sheetPage, sheets);
  let view = renderPage();
  let css = styleText((await inlined(view.container, sheetPage)).doc);
  expect(css).toContain(".at-cap");
  expect(css).not.toContain(".over-cap");
  await tooLarge(1, "over.css");
  cleanup();
  delete caps.HTML_CSS_MAX;

  caps.HTML_IMPORT_DEPTH = 1;
  vi.clearAllMocks();
  const chain: Tree = {
    "css/a.css": '@import "b.css";\n.depth-0 { margin: 0px; }\n',
    "css/b.css": '@import "c.css";\n.depth-1 { margin: 1px; }\n',
    "css/c.css": ".depth-2 { margin: 2px; }\n",
  };
  const chainPage = doc('<link rel="stylesheet" href="css/a.css">', "<p>fake</p>");
  const chained = serve(chainPage, chain);
  view = renderPage();
  css = styleText((await inlined(view.container, chainPage)).doc);
  expect(css).toContain(".depth-0");
  expect(css).toContain(".depth-1");
  expect(css).not.toContain(".depth-2");
  expect(chained.openedPaths()).not.toContain("css/c.css");
  cleanup();
  delete caps.HTML_IMPORT_DEPTH;

  caps.HTML_READS_AT_ONCE = 4;
  vi.clearAllMocks();
  const many: Tree = {};
  for (let i = 0; i < 6; i += 1) many[`img/r${i}.png`] = sized(3, i + 1);
  const manyPage = doc("", imgs(["r0.png", "r1.png", "r2.png", "r3.png", "r4.png", "r5.png"]));
  serve(manyPage, many);
  const served = vi.mocked(viewerBytes).getMockImplementation();
  if (!served) throw new Error("no bytes mock");
  const held: (() => void)[] = [];
  let inFlight = 0;
  let most = 0;
  let release = false;
  vi.mocked(viewerBytes).mockImplementation(async (id: string) => {
    inFlight += 1;
    most = Math.max(most, inFlight);
    if (!release) await new Promise<void>((resolve) => held.push(resolve));
    inFlight -= 1;
    return served(id);
  });
  view = renderPage();
  await waitFor(() => expect(viewerBytes).toHaveBeenCalledTimes(4));
  await new Promise((resolve) => setTimeout(resolve, 100));
  expect(viewerBytes).toHaveBeenCalledTimes(4);
  held.shift()?.();
  await waitFor(() => expect(viewerBytes).toHaveBeenCalledTimes(5));
  release = true;
  while (held.length > 0) held.shift()?.();
  await inlined(view.container, manyPage);
  expect(most).toBe(4);
  cleanup();
  delete caps.HTML_READS_AT_ONCE;

  vi.clearAllMocks();
  const one: Tree = { "img/s.png": sized(8, 7) };
  const onePage = doc("", imgs(["s.png"]));
  serve(onePage, one);
  view = renderPage();
  const full = (await inlined(view.container, onePage)).srcdoc;
  expect(full).toContain(dataUrl(one, "img/s.png"));
  cleanup();
  caps.HTML_SRCDOC_MAX = full.length;
  vi.clearAllMocks();
  serve(onePage, one);
  view = renderPage();
  expect((await inlined(view.container, onePage)).srcdoc).toBe(full);
  expect(statusLine(/Too large to show with its files/)).toBeNull();
  cleanup();
  caps.HTML_SRCDOC_MAX = full.length - 1;
  vi.clearAllMocks();
  serve(onePage, one);
  view = renderPage();
  await findStatus(/Too large to show with its files/);
  expect(srcdocOf(view.container)).toBe(withCsp(onePage));
});
