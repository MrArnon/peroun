// @ts-expect-error the UI's types leave out Node.js
import { readdirSync, readFileSync, statSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { vi } from "vitest";
import { type ViewerFile, viewerClose } from "../../src/api";
import { viewerBytes, viewerOpenRelative, viewerText } from "../../src/viewer/viewerApi";
import { fakeFile } from "../markdown-html-viewer/helpers";

export const HTML_ID = "h-page";
export const OUTSIDE = "Peroun cannot open this file here";
export const MISSING = "The file was moved or deleted";
const FAKE_HASH = "0".repeat(64);

export type Tree = Record<string, string | Uint8Array>;
type Kind = ViewerFile["kind"];

const siteUrl = import.meta.url.replace(
  /app\/ui\/tests\/html-files\/tree\.ts$/,
  "fixtures/viewers-4b/html/site/",
);

export function siteTree(): Tree {
  const out: Tree = {};
  const walk = (dir: string, prefix: string) => {
    for (const name of readdirSync(dir) as string[]) {
      const full = `${dir}${name}`;
      if (statSync(full).isDirectory()) walk(`${full}/`, `${prefix}${name}/`);
      else out[`${prefix}${name}`] = new Uint8Array(readFileSync(full));
    }
  };
  walk(fileURLToPath(siteUrl), "");
  return out;
}

export function sitePage(name: string): string {
  return readFileSync(fileURLToPath(`${siteUrl}${name}`), "utf8");
}

export function htmlFile(name = "index.html"): ViewerFile {
  return fakeFile({
    id: HTML_ID,
    path: `/fake/root/site/${name}`,
    name,
    kind: "html",
    language: "html",
    relative: name,
  });
}

/** The path from the root, or null when `rel` leaves it. */
export function normalize(rel: string): string | null {
  if (rel.startsWith("/") || rel.startsWith("\\")) return null;
  const parts: string[] = [];
  for (const part of rel.split("/")) {
    if (part === "" || part === ".") continue;
    if (part === "..") {
      if (parts.length === 0) return null;
      parts.pop();
    } else parts.push(part);
  }
  return parts.join("/");
}

const bytesOf = (v: string | Uint8Array) =>
  typeof v === "string" ? new TextEncoder().encode(v) : v;

export const MIME: Record<string, string> = {
  png: "image/png",
  svg: "image/svg+xml",
  woff2: "font/woff2",
  woff: "font/woff",
  ttf: "font/ttf",
  otf: "font/otf",
};

function kindOf(path: string): Kind {
  const ext = path.split(".").pop() ?? "";
  if (ext === "png" || ext === "svg") return "image";
  if (ext === "html") return "html";
  if (ext === "css" || ext === "js") return "code";
  return "other";
}

export type Open = { root: string; rel: string; path: string | null; id: string | null };

export type Served = {
  page: string;
  tree: Tree;
  kinds: Record<string, Kind>;
  opens: Open[];
  probes: Map<string, string>;
  closed: Set<string>;
  readAfterClose: string[];
  openedPaths: () => string[];
  readsOf: (path: string) => number;
};

/** Wires the viewer wrappers to a fake root holding `tree`, with the HTML file's text `page`. */
export function serve(page: string, tree: Tree, kinds: Record<string, Kind> = {}): Served {
  let next = 0;
  const served: Served = {
    page,
    tree,
    kinds,
    opens: [],
    probes: new Map(),
    closed: new Set(),
    readAfterClose: [],
    openedPaths: () => served.opens.flatMap((o) => (o.id ? [o.path ?? ""] : [])),
    readsOf: (path) =>
      [...vi.mocked(viewerText).mock.calls, ...vi.mocked(viewerBytes).mock.calls].filter(
        ([id]) => served.probes.get(id) === path,
      ).length,
  };
  const live = (id: string) => {
    if (served.closed.has(id)) served.readAfterClose.push(id);
    const path = served.probes.get(id);
    const value = path === undefined ? undefined : served.tree[path];
    if (value === undefined) throw "The file could not be read";
    return bytesOf(value);
  };
  vi.mocked(viewerOpenRelative).mockImplementation(async (root: string, rel: string) => {
    const path = normalize(rel);
    const open: Open = { root, rel, path, id: null };
    served.opens.push(open);
    if (root !== HTML_ID || path === null) throw OUTSIDE;
    const value = served.tree[path];
    if (value === undefined) throw MISSING;
    next += 1;
    const id = `p-${next}`;
    open.id = id;
    served.probes.set(id, path);
    const name = path.split("/").pop() ?? path;
    const ext = name.split(".").pop() ?? "";
    const kind = served.kinds[path] ?? kindOf(path);
    return fakeFile({
      id,
      path: `/fake/root/site/${path}`,
      name,
      kind,
      bytes: bytesOf(value).byteLength,
      mediaType: kind === "image" ? (MIME[ext] ?? null) : null,
      language: kind === "code" ? ext : null,
      relative: path,
    });
  });
  vi.mocked(viewerText).mockImplementation(async (id: string) => {
    const text = id === HTML_ID ? served.page : new TextDecoder().decode(live(id));
    const content = { text, encoding: "utf-8", crlf: false, hash: FAKE_HASH };
    return content as Awaited<ReturnType<typeof viewerText>>;
  });
  vi.mocked(viewerBytes).mockImplementation(async (id: string) => {
    const bytes = live(id);
    return bytes.slice().buffer as ArrayBuffer;
  });
  vi.mocked(viewerClose).mockImplementation(async (id: string) => {
    served.closed.add(id);
  });
  return served;
}

export function base64(bytes: Uint8Array): string {
  let binary = "";
  for (let i = 0; i < bytes.length; i += 0x8000) {
    binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  }
  return btoa(binary);
}

export function dataUrl(tree: Tree, path: string): string {
  const ext = path.split(".").pop() ?? "";
  return `data:${MIME[ext]};base64,${base64(bytesOf(tree[path]))}`;
}
