import { type ViewerFile, viewerClose } from "../../api";
import { withCsp } from "../frame/srcdoc";
import { viewerBytes, viewerOpenRelative, viewerText } from "../viewerApi";
import { cssRefs } from "./cssUrls";
import {
  HTML_CSS_MAX,
  HTML_FILE_MAX,
  HTML_FILES_MAX,
  HTML_FILES_TOTAL,
  HTML_IMPORT_DEPTH,
  HTML_READS_AT_ONCE,
  HTML_SRCDOC_MAX,
} from "./limits";

export type Skip = "outside" | "large" | "missing";
export type Inlined = {
  html: string | null;
  loaded: number;
  skipped: Record<Skip, string[]>;
  tooLarge: boolean;
};
type Mode = "css" | "image" | "font";

const REFUSED = "cannot open this file here";
const SCHEME = /^[a-zA-Z][a-zA-Z0-9+.-]*:/;
const FONTS: Record<string, string> = {
  woff2: "font/woff2",
  woff: "font/woff",
  ttf: "font/ttf",
  otf: "font/otf",
};
const ext = (path: string) => path.slice(path.lastIndexOf(".") + 1).toLowerCase();
const dirOf = (path: string) => path.slice(0, path.lastIndexOf("/") + 1);

/** The path a reference names, or null when it is not a file beside the page. */
export function target(raw: string): string | null {
  // As the URL parser reads it: ends trimmed, tabs and newlines dropped, backslash as slash.
  const s = raw
    .replace(/^[\0- ]+|[\0- ]+$/g, "")
    .replace(/[\t\n\r]/g, "")
    .replace(/\\/g, "/");
  if (!s || s.startsWith("#") || s.startsWith("//") || SCHEME.test(s)) return null;
  const path = s.replace(/[?#][\s\S]*$/, "");
  if (!path) return null;
  try {
    return decodeURIComponent(path);
  } catch {
    return path;
  }
}

export function join(dir: string, ref: string): string {
  if (ref.startsWith("/")) return ref;
  const out: string[] = [];
  for (const part of (dir + ref).split("/")) {
    if (part === "" || part === ".") continue;
    if (part === ".." && out.length > 0 && out.at(-1) !== "..") out.pop();
    else out.push(part);
  }
  return out.join("/");
}

function base64(bytes: Uint8Array): string {
  let binary = "";
  for (let i = 0; i < bytes.length; i += 0x8000) {
    binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  }
  return btoa(binary);
}

const escapeStyle = (css: string) => css.replace(/<\/style/gi, (m) => `<\\/${m.slice(2)}`);

class Loader {
  loaded = new Set<string>();
  skipped: Record<Skip, Set<string>> = { outside: new Set(), large: new Set(), missing: new Set() };
  private cache = new Map<string, Promise<string | null>>();
  private waiting: (() => void)[] = [];
  private active = 0;
  private count = 0;
  private total = 0;
  private order: Promise<void> = Promise.resolve();

  constructor(private root: string) {}

  load(path: string, mode: Mode): Promise<string | null> {
    const key = `${mode === "css" ? "t" : "b"}:${path}`;
    let found = this.cache.get(key);
    if (!found) {
      found = this.read(path, mode).catch(() => null);
      this.cache.set(key, found);
    }
    return found;
  }

  private async slot() {
    if (this.active < HTML_READS_AT_ONCE) this.active++;
    else await new Promise<void>((r) => this.waiting.push(r));
  }

  // A freed slot passes straight to the next waiter, so a new caller cannot take it first.
  private free() {
    const next = this.waiting.shift();
    if (next) next();
    else this.active--;
  }

  // Caps are reserved in the order of the calls, whatever order the opens answer in.
  private async read(path: string, mode: Mode): Promise<string | null> {
    const before = this.order;
    let reserved = () => {};
    const mine = new Promise<void>((r) => {
      reserved = r;
    });
    this.order = Promise.all([before, mine]).then(() => {});
    let probe: ViewerFile | undefined;
    await this.slot();
    try {
      try {
        probe = await viewerOpenRelative(this.root, path);
      } catch (e) {
        this.skip(String(e).includes(REFUSED) ? "outside" : "missing", path);
        return null;
      }
      if (!probe?.id) return this.skip("missing", path);
      await before;
      if (mode === "image" && probe.kind !== "image") return null;
      const cap = mode === "css" ? Math.min(HTML_CSS_MAX, HTML_FILE_MAX) : HTML_FILE_MAX;
      const size = probe.bytes ?? 0;
      if (this.count >= HTML_FILES_MAX || size > cap || this.total + size > HTML_FILES_TOTAL) {
        return this.skip("large", path);
      }
      this.count++;
      this.total += size;
      reserved();
      let value: string;
      let actual: number;
      if (mode === "css") {
        value = (await viewerText(probe.id)).text;
        actual = value.length;
      } else {
        const bytes = new Uint8Array(await viewerBytes(probe.id));
        const type =
          mode === "font" ? FONTS[ext(path)] : (probe.mediaType ?? "application/octet-stream");
        value = `data:${type};base64,${base64(bytes)}`;
        actual = bytes.byteLength;
      }
      const extra = actual - size;
      if (actual > cap || this.total + extra > HTML_FILES_TOTAL) return this.skip("large", path);
      this.total += extra;
      this.loaded.add(path);
      return value;
    } catch {
      return this.skip("missing", path);
    } finally {
      reserved();
      if (probe?.id) viewerClose(probe.id).catch(() => {});
      this.free();
    }
  }

  private skip(why: Skip, path: string): null {
    this.skipped[why].add(path);
    return null;
  }
}

async function sheet(
  files: Loader,
  css: string,
  dir: string,
  depth: number,
  seen: string[],
  imports = true,
): Promise<string> {
  const refs = cssRefs(css, imports);
  const parts = await Promise.all(
    refs.map(async (r) => {
      const ref = target(r.value);
      if (ref === null) return null;
      const path = join(dir, ref);
      if (r.kind === "import") {
        if (depth >= HTML_IMPORT_DEPTH || seen.includes(path)) return null;
        const text = await files.load(path, "css");
        return text === null ? null : sheet(files, text, dirOf(path), depth + 1, [...seen, path]);
      }
      const data = await files.load(path, FONTS[ext(path)] ? "font" : "image");
      if (data === null) return null;
      return r.kind === "url" ? `url(${data})` : `"${data}"`;
    }),
  );
  let out = "";
  let at = 0;
  refs.forEach((r, i) => {
    const part = parts[i];
    if (part === null) return;
    out += css.slice(at, r.start) + part;
    at = r.end;
  });
  return out + css.slice(at);
}

/** The page with its stylesheets, images and fonts inlined, from an inert parse. */
export async function inlinePage(text: string, root: string): Promise<Inlined> {
  const files = new Loader(root);
  const doc = new DOMParser().parseFromString(text, "text/html");
  for (const b of doc.querySelectorAll("base")) b.remove();
  const jobs: Promise<unknown>[] = [];
  const image = (el: Element, attr: string, at = 0, length?: number) => {
    const value = el.getAttribute(attr) ?? "";
    const end = length === undefined ? value.length : at + length;
    const ref = target(value.slice(at, end));
    if (ref === null) return;
    jobs.push(
      files.load(join("", ref), "image").then((data) => {
        if (data !== null) el.setAttribute(attr, value.slice(0, at) + data + value.slice(end));
      }),
    );
  };
  const srcset = (el: Element) => {
    const m = /^[\t\n\f\r ,]*([^\t\n\f\r ]*)/.exec(el.getAttribute("srcset") ?? "") ?? ["", ""];
    image(el, "srcset", m[0].length - m[1].length, m[1].replace(/,+$/, "").length);
  };
  const stylesheet = (el: Element) => {
    const ref = target(el.getAttribute("href") ?? "");
    if (ref === null) return;
    const path = join("", ref);
    jobs.push(
      files.load(path, "css").then(async (css) => {
        if (css === null) return;
        const style = doc.createElement("style");
        const media = el.getAttribute("media");
        if (media) style.setAttribute("media", media);
        style.textContent = escapeStyle(await sheet(files, css, dirOf(path), 0, [path]));
        el.replaceWith(style);
      }),
    );
  };
  const rewrite = (css: string, imports: boolean, put: (css: string) => void) =>
    jobs.push(sheet(files, css, "", 0, [], imports).then((out) => out !== css && put(out)));
  const rules: [string, (el: Element) => void][] = [
    ["link[rel~=stylesheet i][href]", stylesheet],
    [
      "style",
      (el) => rewrite(el.textContent ?? "", true, (c) => (el.textContent = escapeStyle(c))),
    ],
    [
      "[style]",
      (el) => rewrite(el.getAttribute("style") ?? "", false, (c) => el.setAttribute("style", c)),
    ],
    ["img[src], input[type=image i][src]", (el) => image(el, "src")],
    ["img[srcset], picture source[srcset]", srcset],
    ["video[poster]", (el) => image(el, "poster")],
    ["image[href]", (el) => image(el, "href")],
    ["image", (el) => el.hasAttribute("xlink:href") && image(el, "xlink:href")],
  ];
  for (const el of doc.querySelectorAll(rules.map(([s]) => s).join(","))) {
    for (const [s, run] of rules) if (el.matches(s)) run(el);
  }
  await Promise.all(jobs);
  const doctype = doc.doctype ? new XMLSerializer().serializeToString(doc.doctype) : "";
  const html = doctype + doc.documentElement.outerHTML;
  const tooLarge = files.loaded.size > 0 && withCsp(html).length > HTML_SRCDOC_MAX;
  const list = (why: Skip) => [...files.skipped[why]];
  return {
    html: files.loaded.size > 0 && !tooLarge ? html : null,
    loaded: files.loaded.size,
    skipped: { outside: list("outside"), large: list("large"), missing: list("missing") },
    tooLarge,
  };
}
