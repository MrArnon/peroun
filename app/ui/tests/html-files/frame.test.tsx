import { cleanup, fireEvent, render, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { viewerClose } from "../../src/api";
import { withCsp } from "../../src/viewer/frame/srcdoc";
import { HTML_FILE_MAX } from "../../src/viewer/html/limits";
import { viewerBytes, viewerOpenRelative, viewerText } from "../../src/viewer/viewerApi";
import {
  control,
  findStatus,
  inlined,
  META,
  parse,
  plain,
  renderPage,
  srcdocOf,
  styleText,
  tooltipOf,
  view,
} from "./harness";
import { dataUrl, HTML_ID, htmlFile, serve, sitePage, siteTree, type Tree } from "./tree";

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

function expectSandboxed(frame: HTMLIFrameElement) {
  expect(frame.getAttribute("sandbox")).toBe("");
  expect(frame.getAttribute("referrerpolicy")).toBe("no-referrer");
  expect(frame.getAttribute("title")?.length).toBeGreaterThan(0);
  expect(frame.hasAttribute("srcdoc")).toBe(true);
  expect(frame.hasAttribute("src")).toBe(false);
  expect(frame.hasAttribute("allow")).toBe(false);
}

test("frame_attributes_are_unchanged", async () => {
  const tree = siteTree();
  const page = sitePage("index.html");
  serve(page, tree);
  const open = vi.mocked(viewerOpenRelative).getMockImplementation();
  if (!open) throw new Error("no open mock");
  let release = () => {};
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  vi.mocked(viewerOpenRelative).mockImplementation(async (root: string, rel: string) => {
    await gate;
    return open(root, rel);
  });
  const host = document.body.appendChild(document.createElement("div"));
  const seen: string[] = [];
  const push = (value: string | null) => {
    if (value && seen.at(-1) !== value) seen.push(value);
  };
  const handle = (records: MutationRecord[]) => {
    for (const r of records) {
      if (r.type === "attributes" && r.attributeName === "srcdoc") push(r.oldValue);
    }
    push(host.querySelector("iframe")?.getAttribute("srcdoc") ?? null);
  };
  const observer = new MutationObserver(handle);
  observer.observe(host, {
    subtree: true,
    childList: true,
    attributes: true,
    attributeOldValue: true,
  });
  try {
    render(view(), { container: host });
    await plain(host, page);
    await new Promise((resolve) => setTimeout(resolve, 50));
    expect(srcdocOf(host)).toBe(withCsp(page));
    release();
    const { srcdoc, doc: out } = await inlined(host, page);
    await findStatus(/files? loaded/);
    await new Promise((resolve) => setTimeout(resolve, 50));

    const frames = host.querySelectorAll("iframe");
    expect(frames).toHaveLength(1);
    expectSandboxed(frames[0]);
    expect(srcdoc).toMatch(/^<!doctype html>/i);
    expect(srcdoc.split("Content-Security-Policy")).toHaveLength(2);
    expect(withCsp(srcdoc.replace(META, ""))).toBe(srcdoc);
    const first = out.head.firstElementChild;
    expect(first?.getAttribute("http-equiv")).toBe("Content-Security-Policy");
    expect(styleText(out)).toContain("rgb(10, 140, 60)");
    expect(styleText(out)).toContain(".from-deep");
    expect(out.getElementById("plain")?.getAttribute("src")).toBe(dataUrl(tree, "img/pic.png"));

    await new Promise((resolve) => setTimeout(resolve, 0));
    handle(observer.takeRecords());
    expect(seen).toEqual([withCsp(page), srcdoc]);
  } finally {
    observer.disconnect();
  }
});

test("without_its_files_switch", async () => {
  const tree = siteTree();
  const page = doc("", '<img id="pic" src="img/pic.png" alt="a">');
  serve(page, tree);
  const first = renderPage();
  await inlined(first.container, page);
  fireEvent.click(control("Without its files"));
  await plain(first.container, page);
  expect(control("With its files")).toBeInTheDocument();
  first.unmount();

  vi.clearAllMocks();
  const other = doc("", '<img id="pic2" src="img/pic-2x.png" alt="b">');
  serve(other, tree);
  const second = renderPage(htmlFile("other.html"));
  await plain(second.container, other);
  await new Promise((resolve) => setTimeout(resolve, 50));
  expect(viewerOpenRelative).not.toHaveBeenCalled();
  expect(srcdocOf(second.container)).toBe(withCsp(other));

  fireEvent.click(control("With its files"));
  const { doc: out } = await inlined(second.container, other);
  expect(out.getElementById("pic2")?.getAttribute("src")).toBe(dataUrl(tree, "img/pic-2x.png"));
  expect(control("Without its files")).toBeInTheDocument();
});

test("loaded_and_skipped_counts", async () => {
  const tree: Tree = {
    ...siteTree(),
    "img/huge.png": new Uint8Array(HTML_FILE_MAX + 1),
    "css/plain.css": ".plain-marker { margin: 1px; }\n",
  };
  const page = doc(
    '<link rel="stylesheet" href="css/plain.css">',
    '<img src="img/pic.png" alt="a"><img src="img/pic-2x.png" alt="b">' +
      '<img src="../outside/x.png" alt="d"><img src="../../far/y.png" alt="e">' +
      '<img src="img/missing.png" alt="f"><img src="img/huge.png" alt="g">' +
      '<img src="../outside/&lt;i&gt;fake.png" alt="h">',
  );
  serve(page, tree);
  const { container } = renderPage();
  await inlined(container, page);

  await findStatus(/\b3 files loaded/);
  const outside = await findStatus(/\b3 files not loaded \(outside the folder\)/);
  for (const name of ["x.png", "y.png", "<i>fake.png"]) {
    expect(tooltipOf(outside)).toContain(name);
  }
  const missing = await findStatus(/\b1 files? not loaded \(not found\)/);
  expect(tooltipOf(missing)).toContain("missing.png");
  const large = await findStatus(/\b1 files? not loaded \(too large\)/);
  expect(tooltipOf(large)).toContain("huge.png");
  expect(container.querySelector("i")).toBeNull();
});

test("probe_ids_are_closed", async () => {
  const tree = siteTree();
  const page = sitePage("index.html");
  const served = serve(page, tree, { "img/pic-2x.png": "other" });
  const { container } = renderPage();
  await inlined(container, page);
  await findStatus(/files? loaded/);
  await waitFor(() => {
    for (const id of served.probes.keys()) expect(served.closed.has(id), id).toBe(true);
  });
  expect(served.probes.size).toBeGreaterThan(0);
  expect(viewerClose).not.toHaveBeenCalledWith(HTML_ID);
  expect(served.readAfterClose).toEqual([]);

  const closeOrder = (id: string) =>
    Math.min(
      ...vi
        .mocked(viewerClose)
        .mock.calls.flatMap(([c], i) =>
          c === id ? [vi.mocked(viewerClose).mock.invocationCallOrder[i]] : [],
        ),
    );
  const reads = [vi.mocked(viewerText), vi.mocked(viewerBytes)];
  for (const id of served.probes.keys()) {
    for (const read of reads) {
      read.mock.calls.forEach(([c], i) => {
        if (c === id) expect(read.mock.invocationCallOrder[i]).toBeLessThan(closeOrder(id));
      });
    }
  }
});

test("reload_reads_every_file", async () => {
  const tree: Tree = {
    "css/a.css": ".sheet-one { background: url(../img/b.png); }\n",
    "img/b.png": new Uint8Array([0x89, 0x50, 0x4e, 0x47, 1]),
    "img/c.png": new Uint8Array([0x89, 0x50, 0x4e, 0x47, 2]),
  };
  const page = doc(
    '<link rel="stylesheet" href="css/a.css">',
    '<img id="c" src="img/c.png" alt="c">',
  );
  const served = serve(page, tree);
  const file = htmlFile();
  const { container, rerender } = render(view(file, { reloadKey: 0 }));
  const first = await inlined(container, page);
  expect(styleText(first.doc)).toContain(".sheet-one");
  const paths = ["css/a.css", "img/b.png", "img/c.png"];
  const before = Object.fromEntries(paths.map((p) => [p, served.readsOf(p)]));
  for (const p of paths) expect(before[p], p).toBeGreaterThan(0);
  expect(vi.mocked(viewerText).mock.calls.filter(([id]) => id === HTML_ID)).toHaveLength(1);

  tree["css/a.css"] = ".sheet-two { background: url(../img/b.png); }\n";
  tree["img/b.png"] = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 3]);
  tree["img/c.png"] = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 4]);
  rerender(view(file, { reloadKey: 1 }));
  await waitFor(() => {
    const out = parse(srcdocOf(container));
    expect(styleText(out)).toContain(".sheet-two");
    expect(styleText(out)).toContain(dataUrl(tree, "img/b.png"));
    expect(out.getElementById("c")?.getAttribute("src")).toBe(dataUrl(tree, "img/c.png"));
  });
  expect(vi.mocked(viewerText).mock.calls.filter(([id]) => id === HTML_ID)).toHaveLength(2);
  for (const p of paths) expect(served.readsOf(p), p).toBeGreaterThanOrEqual(2 * before[p]);
});
